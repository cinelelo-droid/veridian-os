# vfscore-r2-corr — corrective closing REVIEW-VFSCORE-R1

Lane: `corr/vfscore-r2` off `rev/vfscore-r1` (f364c6ce).
Closes the three findings of `vfscore-r1-rev-1`
(`docs/reviews/REVIEW-VFSCORE-R1.md`, REVISE — 0c/0M/1m/2n) on
`crates/veridian-vfs-core` + the r01a-host pin farm. Production edits
allowed and made: `server.rs` + `fs_mock.rs` moved; kernel/src
untouched. One commit `vfscore-r2-corr: ×1`.

## R-VFSCORE-R1-1 (minor) — declaration census is recursive — CLOSED

`r_vfscore_r1_corr::r4_every_pin_file_declared_once` was rewritten
from a flat `read_dir` over `src/` into a full module-tree walk:

- BFS from `lib.rs` resolves every `mod`/`pub mod`/`pub(..) mod`
  declaration and every `#[path = "..."]` attribute mount (resolved
  relative to the declaring file's directory — e.g.
  `virtio_tests/queue/vio7a_r2_format_event_debug.rs` mounts
  `queue/support/mod.rs`), covering both the `foo.rs`↔`foo/` and
  `dir/mod.rs` shapes.
- Every `.rs` file under `kernel/tests/r01a-host/src` at ANY depth must
  now be reached by exactly one declaration. The double-declared case
  trips a second pass (`decls` map must be all-1).
- The `p.is_dir() → continue` skip is gone; directories recurse.
- Dead files are handled per the mandate: an explicit `ALLOWLIST`
  `(relpath, reason)` const is the only escape — it is EMPTY because
  the measured tree has none (492 `.rs` files, all declared exactly
  once, 0 dead — verified by a Python re-derivation of the walk before
  the pin was written).
- Sanity floor raised to `files > 400` matching the recursive census.

No genuinely dead nested file exists, so none had to be declared or
allow-listed.

## R-VFSCORE-R1-2 (note) — refused open/create side-effect-free by
## construction — CLOSED

`MockFsDriver::open` (server.rs) was restructured so every fallible
pure-read runs before the first mutation, and each post-mutation
fallible arm carries a rollback:

- exists-branch: `fs.lookup → fs.get_node → dir-kind checks →
  fs.file_size` (hoisted; skipped — not moved — on the TRUNC|WRITE
  shape since a truncate yields offset 0 by definition, preserving the
  APPEND+TRUNC semantics) — all before `fs.open_node`, now the FIRST
  mutation.
- `fs.truncate` rides `if let Err(e) = ... { let _ = fs.close_node(id);
  return Err(e) }` — a failed truncate rolls the open_count bump back.
- create-branch: `fs.create_file` mints, then `fs.open_node` on
  `if let Err` unwinds with `fs.remove_node` — no orphan survives a
  refused open-create.
- `self.next_handle` commits after all fs mutation — a refused open
  leaves handle ids and slots untouched.
- `MockFsDriver::create` carries the same `open_node → remove_node`
  unwind (the `?` arm is gone).
- `fs_mock`: `create_file`'s and `create_dir`'s trailing `add_child`
  `?` now unwind the minted node (and the data slot in `create_file`),
  so a refused mint leaves no orphan node cell and frees the slot —
  the dead-fail shape the review documented is gone there too.

Fault-injection by construction, not by argument: `InMemoryMockFs`
grew three `#[cfg(test)]` `Cell<bool>` one-shot knobs
(`fail_open_node_once`, `fail_truncate_once`, `fail_add_child_once`)
checked at the top of each method. Five new host tests drive them:

- `test_driver_open_fail_open_node_leaves_fs_untouched` — refused
  existing-file open (incl. the TRUNC leg) leaves `fs` byte-identical
  (`assert_eq!(fs, before)`) and the handle counter un-advanced.
- `test_driver_open_fail_truncate_rolls_back_open_count` — the
  open_count bump is rolled back and file contents are intact.
- `test_driver_open_create_fail_open_node_unlinks_mint` — the minted
  node is unlinked+reclaimed (path gone, `len()==1`, retry re-mints
  the same id).
- `test_driver_create_fail_open_node_unlinks_mint` — same for
  `create`.
- `test_fs_create_file_fail_add_child_leaves_no_orphan` — a failed
  `add_child` frees node cell + data slot (`len()==1`, id 2 reusable).

One footprint pin was re-aimed (+marker): `size_of::<VfsServer>()`
grew 464,688 → 464,752 (4 driver slots × the cfg(test) Cells on the
embedded `InMemoryMockFs`s).

## R-VFSCORE-R1-3 (note) — r_u36 strength restored — CLOSED

- Marker census: `marked >= 126` floor replaced by `assert_eq!(marked,
  126)` — the exact measured count over the now-recursive walk. The
  u36 wave is a fixed historical event, so an exact pin is strictly
  stronger than any floor: it trips on both shrinkage and marker
  spam. (Option (b) of the review mandate — re-derive the real count
  and justify a stronger check.)
- FAMILIES member check: the `|| s.contains("\"| U\",")` umbrella
  admit is removed; every listed file must contain the literal
  `"| U36 |",` member.
- The 10 files that lacked the literal (`r_llm_audit1`, `r_lo_rev1`,
  `r_pci_rev1`, `r_plat_rev1`, `r_plat_wire2`, `r_plat_wire2_rev`,
  `r_plat_wire_r1_corr`, `r_plat_wire_rev1`, `r_urt_r1_corr`,
  `r_urt_rev1`) now carry `"| U36 |",` — added, not loosened, each
  marked `Re-aim (vfscore-r2-corr)`.

## Rev-pin conversion (equal-or-stronger, all marked)

- `r_vfscore_r1_rev1.rs`: `f1_declaration_census_is_flat_only` →
  `closed_r1f1_census_is_recursive` (asserts the recursive walk,
  `#[path]` handling, ALLOWLIST, and the skip's absence);
  `f2_post_mutation_arms_are_dead_fail` →
  `closed_r1f2_refused_open_side_effect_free` (asserts reads <
  open_node < rollback'd truncate < install, the create unwind, the
  fault knobs, the unwind arms, and all five fault tests);
  `f3_u36_resurrection_weakened_asserts` →
  `closed_r1f3_u36_strength_restored`. Its `closed_r1_*` ordering pins
  re-aimed to the new order (open_node is the first mutation).
- `r_vfscore_r1_corr.rs`: `r1_open_admission_precedes_mutation` and
  `r1_mock_census_check_then_act` re-aimed to the new first-mutation +
  rollback shapes.
- `r_vfscore_rev1.rs`, `r_vfscore_corr.rs`, `r_vfscore_audit1.rs`:
  create-body/`fs.truncate(id)?` needles re-aimed to the rollback-arm
  shapes (strictly stronger — they now require the unwinds too).

## Bookkeeping

- Pin module `kernel/tests/r01a-host/src/r_vfscore_r2_corr.rs`,
  `pub mod r_vfscore_r2_corr;` at lib.rs END; `successor_admits`
  MODS/ROWS extended (sorted inserts, both marked).
- Ledger row `| vfscore-r2-corr |` at `## U-ledger` END.
- Sidecar `kernel/logs/solo-integration/vfscore-r2-corr.cmd.txt`
  carries the verbatim gate tails.

## Gates

All verbatim tails in the sidecar:

- host pins: `cd /tmp && RUST_MIN_STACK=16777216 cargo test
  --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — GREEN
- vfs-core crate tests: `cd /tmp && RUST_MIN_STACK=16777216 cargo test
  --manifest-path crates/veridian-vfs-core/Cargo.toml` — GREEN
- `bash tools/check-abi-freeze.sh` — PASS
- `cargo check -p veridian-kernel` — clean (preexisting warnings)
- `cargo check -p veridian-kernel -p veridian-shared -p shell -p
  userland_rt -p assistant` — clean
