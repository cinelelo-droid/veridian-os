# WAVE-A-C6 — the pin sweep + docs close-out

Lane `feat/wave-a-c6` · commits `wave-a-c6: ×N` · base
`hoplite/parion-f1e092d0` tip at lane start (`fda76cf6`).

Step 6 (final) of `docs/plans/WAVE-A-INIT-SLIM-MAP.md` §6: pure
close-out — no code motion. `init/src/main.rs` stands at **452 LoC**
(6,156 at map time, `26c3103e`), init/src totals **7,154 LoC** across
exactly eight files, and the whole evidence stack lives in
`bootcheck/src/` (`gauntlet.rs`, `choreo.rs`, `payload_{common,echo,
shmem,console,shell,registry}.rs`).

## Pin sweep result

Every `r_wave_a_c1..c5` needle was re-verified against merged truth:
the host suite is green at the lane base (6074 passed / 0 failed /
19 ignored) — each step's successor lanes already re-aimed the
moved-surface needles in place, so **zero stale host pins** needed
re-derivation this step. The sweep surfaced exactly one stale *source*
needle: `init/src/spawn_door.rs`'s module doc still claimed init's main
thread "parks in `sender_loop`" — since wave-a-c3 `sender_loop` lives
in the bootcheck domain and init parks in the post-
`signal_bootcheck_ready` yield loop. Re-derived in place
(1,312 → 1,314), and `r_audit_door1`'s spawn_door LoC cell re-aimed
(`Re-aim (wave-a-c6)`).

## Census cells → central table

`expected_count` gains the remaining init/src per-file cells at final
truth — `loader.rs` 4,030, `loader/claim_span.rs` 191,
`loader/spawn_pool.rs` 318, `proc_table.rs` 251, `runtime.rs` 511,
`spawn_door.rs` 1,314, `tar.rs` 87 (`init/src/main.rs` was already at
452). No new `||`-joined disjuncts anywhere — the disjunct-admission
census stays at its pinned value.

## `r_wave_a_c6` pin surface

- `init_src_file_set_and_loc_final` — the init/src tree is exactly the
  eight production files, each at `expected_count` LoC, total 7,154;
  `init/src/registry_srv.rs` stays gone.
- `init_main_item_census` — main.rs item census: exactly 6 `fn` items
  (`df_gate_probe`, `provision_bootcheck_authority`,
  `signal_bootcheck_ready`, `_start`, `print_u64`, `panic`) and 5 `mod`
  decls (`runtime`, `loader`, `proc_table`, `spawn_door`, `tar`).
- `no_payload_left_in_init` — tree-wide absence of every moved needle:
  `PAYLOAD_START/END`, `fn validate_multi_process(`, the reg_doomed set,
  `fn sender_loop(`/`fn receiver_loop(`/the r01c2 loops,
  `mod registry_srv;`, `.registry_srv.text`, `INIT_IMAGE_BASE`,
  `ENABLE_EXPERIMENTAL_MULTI_PROCESS_TEST`, `ai_daemon_entry`,
  `demand_test_thread_entry`, `ioport_test_thread`, `use bootcheck::` —
  plus init/linker.ld collecting no `.echo_srv`/`.shmem_srv`/
  `.console_srv`/`.shell`/`.registry_srv` `.text` section.
- `moved_surfaces_live_in_bootcheck` — positive corroboration that the
  c1–c5 pins' homes still bind: gauntlet legs + `[init-tx] sender
  online`, the three choreo threads, all six payload modules.
- `plan_closes_with_per_step_table` — §8's pinned per-step table:
  6,156 → 6,156 → 4,514 → 1,035 → 1,040 → 452.
- `bookkeeping_and_ledger` / `reaim_census` — doc + sidecar + ledger
  END row + lib.rs END decl + successor_admits self-admission;
  `Re-aim (wave-a-c6)` census 4 in lib.rs (MODS/ROWS inserts,
  expected_count block, END decl) + 1 in r_audit_door1.

## Plan doc close-out

`docs/plans/WAVE-A-INIT-SLIM-MAP.md` gains **§8 Close-out — Wave A
complete**: the per-step `main.rs` LoC table (6,156 → 4,514 → 1,035 →
1,040 → 452), the final per-file init/src census (7,154 vs 13,226 at
map time), and the §7 `registry_srv` disposition resolved (the twin
moved wholesale to `bootcheck/src/payload_registry.rs` under A-c5).

Per-step `init/src/main.rs` LoC: pre-A 6156 → A-c1 6156 → A-c2 4514 →
A-c3 1035 → A-c4 1040 → A-c5 452.
