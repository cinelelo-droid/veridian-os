# REVIEW-VFSCORE-R1 — adversarial review of the a-vfscore-r1-corr corrective

Date: 2026-09-27. Branch `rev/vfscore-r1` off `hoplite/parion-f1e092d0`
(head `6388010f`, which carries the corrective merge `8213169c` of lane
`a/vfscore-r1-corr` = `b3fbde07` "a-vfscore-r1-corr: ×1"). Review lane —
findings filed, no code fixed (pin file + this report + ledger row +
sidecar only; zero kernel/src and zero crates/ bytes moved).

Under review: the corrective's claim to close all four findings of
`docs/reviews/REVIEW-VFSCORE-1-2026-09-26.md` (`vfscore-rev-1`, REVISE
`0c/0M/2m/2n`) on `crates/veridian-vfs-core` plus its orphan pin-mod
declarations (`r_mtcore_audit1`, `r_u36`). Audit under closure:
`docs/audit-vfscore-1.md` (0c/4M/13m/3n). Chain: audit-vfscore-1 ->
a-vfscore-corr (20/20) -> vfscore-rev-1 -> a-vfscore-r1-corr ->
this review.

Verdict: **REVISE** — `0c/0M/1m/2n` (0 critical / 0 major / 1 minor /
2 notes). All four findings verify closed at mechanism level; the
minor is the R-4 census fix's own blind spot.

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|---------------------------|------------------|
| R-VFSCORE-R1-1 | **minor** | `kernel/tests/r01a-host/src/r_vfscore_r1_corr.rs:305-346` (`r4_every_pin_file_declared_once`) | **The declaration census is non-recursive — the dead-pin hole survives at depth >=1.** The pin iterates `std::fs::read_dir(src/)` flat and `continue`s on `p.is_dir()` (:314-316), then asserts every top-level `*.rs` stem has exactly one `pub mod {stem};` line in lib.rs. But the farm nests **72 `.rs` files** under `pm_tests/` (21), `phase3_tests/` (8), `phase2_tests/` (6), `virtio_tests/` (14 incl. the `queue/` subtree), `virtio_test_support/` (3), `platform/` (5, nested `broker/`+`synthetic/`), `mm_s7a/` — all reachable only through parent `mod` decls (`pm_tests.rs`, `queue/mod.rs`) or `#[path = "support/mod.rs"]` attributes (`queue/vio7a_r2_format_event_debug.rs:13`), none of which the census consults. A lane that drops `pm_tests/foo.rs` undeclared lands dead pins exactly as `r_mtcore_audit1` did — and the census still reports "every pin file declared exactly once", which is now *overclaimed*: it certifies 419 top-level files while the nested tier sits outside the invariant. The class R-4 closed is narrower than the hole R-4 filed. | Recurse the census: walk `src/` depth-first, resolve each stem against its carrier (`{dir}.rs`/`{dir}/mod.rs` parent decls, plus `#[path]` attrs), or pin the documented invariant "lane pin files live at `src/*.rs` only" so a nested drop trips. |
| R-VFSCORE-R1-2 | note | `crates/veridian-vfs-core/src/server.rs:487-503` (`open`), `:778-779` (`create`) | **Partial-state-on-Err residue survives on dead-fail arms.** Post-fix ordering is checks -> `fs.truncate`/`fs.create_file` -> `fs.open_node(node_id)?` -> `fs.get_node`/`fs.file_size`? -> install. Every `?` after the first mutation is unreachable in practice: `open_node` resolves a freshly-minted id and bumps `open_count` with `saturating_add` (fs_mock.rs:932-937 — never errors on count); `get_node`/`file_size` fail only on a vanished/typed node the call just resolved. So "a refused open is side-effect-free" holds today **by dead-fail, not by construction** — if `open_node` ever becomes fallible (per-driver open caps, quota), the R-1 class reopens silently (mutation committed, typed refusal returned). Sibling arm: `fs_mock::create_file`'s `add_child(parent_id, id)?` (:478) trails `nodes[id] = Some(node)` — same dead-fail shape via `check_dir_has_room`. | Preferable-but-not-required: hoist the open_count bump's fallibility into the reservation phase, or comment that the post-mutation `?` arms are dead-fail by construction (done in prose here; the pin binds `saturating_add` so a fallible `open_node` trips it). |
| R-VFSCORE-R1-3 | note | `kernel/tests/r01a-host/src/r_u36.rs:423-427` (`"| U"` umbrella admit), `:473-480` (`marked >= 126`) | **The resurrected r_u36 asserts were weakened, not just re-aimed.** Two edits inside the never-compiled file bind weaker going forward: the 16-file FAMILIES member check now admits `"| U"` (umbrella) in place of `"| U36 |",` — required, since 9/16 listed files (`r_llm_audit1`, `r_lo_rev1`, `r_pci_rev1`, `r_plat_rev1`, `r_plat_wire2`, `r_plat_wire2_rev`, `r_plat_wire_r1_corr`, `r_plat_wire_rev1`, `r_urt_r1_corr`, `r_urt_rev1`) never carried the literal member and the original assert could never have passed — but a listed file can now drop the literal member unnoticed. And the re-aim wave floor moved `>= 140 -> >= 126`, re-derived at the measured on-disk census (verified: exactly 126 files carry `Re-aim (u36)` today). Both edits are honest re-derivations of never-run asserts (the file was the R-4 hole's second instance); recorded so the strength loss is on the books, not hidden. | None required — disposition recorded; a future lane can re-tighten the umbrella admit per-file if it wants the literal member back. |

## Claim verification (all four — verified in merged truth `6388010f`)

**1. R-1 — `MockFsDriver::open` admission-before-mutation: VERIFIED.**
server.rs:464-478 hoists all three admission checks (`next_handle == 0`
-> `InternalError` :466; the 64-slot `.position(is_none)` ->
`TooManyOpenFilesGlobal` :470-474; `checked_add(1)` mint guard
:475-478) above the `fs.exists(path)` branch (:479). Mutation legs —
`fs.truncate(id)?` :491 and `fs.create_file(path, ...)` :495 — sit
strictly after, `fs.open_node(node_id)?` :503 trails them, install
:523 last. A table-full `open(TRUNC|WRITE)` returns
`TooManyOpenFilesGlobal` with the fs untouched; `open(CREATE)` on a
full table mints nothing. Cross-check at mechanism level: the minted
`DriverHandle::new(self.next_handle)` is consumed only on the success
path (`self.next_handle = next_handle_after` :504 runs after
`open_node`), so an Err mid-body leaves counter and slot uncommitted —
no phantom handle values burned. Mock census re-derived:
`create` (:765-781) and `duplicate_handle` (:718-733) were already
check-then-act; `close`/`read`/`write`/`seek`/`stat`/`readdir` all
resolve `state(handle)`/`slot_idx` (`BadHandle`) before any `fs.` touch
(`#[cfg(test)]` counters fire first — instrumentation, not mutation).
The dispatch-level twins already reserve via
`OpenFileTable::prepare_allocation`/`commit_prepared_allocation`
(:1596-1617) — check-then-act at both layers now.

**2. R-2 — teardown free-ordering: VERIFIED.**
`NamespaceView::unmount` (namespace.rs:225-227) frees BEFORE clearing
`visible_mounts[idx]` — a failed `free` returns `Err` with the cell
still listed, so the id stays visible to `resolve_with` (which skips
absent registry ids via `lookup -> continue`, mount.rs:491-494) and
to the teardown sweep — no allocated-but-invisible window.
`remove_namespace` (:406-424) keeps `take()`-commits-removal, then
drains every owned id best-effort under `if let Err(e) =
registry.free(*mount_id)` (:415) — `first_err` recorded, sweep
completes, error reported after (:421-423). Every id is attempted on
every exit path; the propagating mid-loop `?` is gone. `free` census
re-derived: still exactly three in-crate callers — mount rollback
`let _ =` :205 (dead-fail on a just-minted id), unmount :225, drain
:415. Residual asymmetry (Err reported on a committed removal) is
documented in the new comment and is informational only — nothing is
leaked. `MountTable::unmount`/`unmount_by_mount_id` (mount.rs:274-290)
is a different type (`slots` of `MountEntry`, not `MountId`) — outside
the class, verified no shared state.

**3. R-3 — doc retitle: VERIFIED.** `docs/a-vfscore-corr.md` F-1-1
bullet now names `open(TRUNC)`/`write` and states the wire alphabet
has no `set_len`/`truncate` op; the phantom-gate phrasing is gone.
Alphabet re-derived: `VfsOpcode::from_raw` still spans 1..=18 with no
SetLen/Truncate (ipc.rs:104-118); `handle_open`'s RO gate
(resolution.is_read_only + write-intent flags, server.rs:3943-3951)
covers the truncation path as claimed.

**4. R-4 — orphan pin mods declared + census: VERIFIED (with the
R-VFSCORE-R1-1 blind spot).** lib.rs now declares
`pub mod r_mtcore_audit1;`, `pub mod r_u36;`, and
`pub mod r_vfscore_r1_corr;` at END (:10875-10888). Suite evidence:
all 16 `r_mtcore_audit1::*` and 9 `r_u36::*` tests compile, run, and
pass (5507/0/19) — the files assert real mechanism pins (mtcore
quant/Vnni ordering, u36 runner/trap machinery), non-vacuous.
`r4_every_pin_file_declared_once` binds decl-exactly-once per
top-level stem via decl-line filtering (comment-quoted decls don't
count — correctly distinguishes declaration from mention) and a
`files > 100` floor against dir-move.

## Axis dispositions (verified, not findings)

- **Mutation legs**: `fs.exists` -> `lookup` -> `get_node` are
  read-only; the dir/file-type refusals (`NotDirectory`/`IsDirectory`)
  precede both mutation arms — a refused open on a type mismatch
  mutates nothing.
- **`create_file` internals**: all checks (`is_empty`, `AlreadyExists`
  via `lookup`, `FileTooLarge`, `find_parent_and_name`,
  `check_dir_has_room`, `alloc_node`) precede `nodes[id] = Some(node)`;
  `add_child`'s trailing `?` is dead-fail (room proven). Same shape
  bound under R-VFSCORE-R1-2.
- **`close` direction**: `fs.close_node` precedes slot drop — a failed
  decrement keeps the handle (safe direction; opposite polarity of
  R-1, correct).
- **Axes sweep at HEAD**: `..` normalization fails closed at depth 0
  (path.rs:400-408); mount-crossing is longest-prefix + CrossDevice +
  dual-RO in rename; `FdTable::set`/`close`/`allocate` state machine
  unchanged (Busy on Reserved/in-flight, close consumes every
  entry-carrying state); wire bounds `payload_size <=
  VFS_MAX_PAYLOAD_SIZE` on request+reply validate; per-op DAC via
  `lookup_authorized` + `required_dac_bit` fail-closed `Option`. None
  touched by the corrective; all hold.
- **Re-aim audit (corrective's own edits)**: r_vfscore_rev1 finding
  pins inverted to closure pins in place (assert fixed-shape now —
  trip on regression), END-pins unioned through `successor_admits`;
  r_mtcore_audit1's two END-pins admit via the union; r_vfscore_audit1/
  r_vfscore_corr free-shape asserts updated to the drain shape plus a
  `!contains("registry.free(*mount_id)?")` anti-regression needle —
  equal-or-stronger. r_u36's three edits are the exception, filed as
  R-VFSCORE-R1-3.

## Re-aim markers

`/* Re-aim (vfscore-r1-rev-1) */` admits `crate::successor_admits(...)`
into every pin tripped by this lane's END placements — suite-driven,
one file per failure; own-row predicates untouched.

## Verdict — REVISE `0c/0M/1m/2n`

All four vfscore-rev-1 findings verified closed at mechanism level;
both resurrected pin mods compile, run green, and assert non-vacuously.
The minor is self-inflicted by the fix: the declaration census that
closed R-4 is non-recursive, so the same dead-pin hole survives at
depth >=1 across 72 nested files. Next corrective should take R-1;
the notes are documentation-level.
