# CORR-W25-COMPONENT -- corrective leg closing F-CMP-1..5

Lane `corr-w25-component` at `wave1-integration` tip
`f69a382c6` (the `w25-audit-component` merge tip, PR #858)
healing the five `n` OPEN findings of the deep hostile
static audit of `kernel/src/component/` -- report
`docs/tracku/AUDIT_COMPONENT.md`, verdict 0c/0M/0m/5n.
REAL heal: production-code changes confined to
`kernel/src/component/{consumer,ustar,validator,collection}.rs`;
the armed audit defect pins
`r_audit_component::defect_cmp_1..5` flip green via real
literals -- their asserts were never edited.

## F-CMP-1 (n) -- dependency-derived launch order

`orders[i] = i as u32` was synthesized from frame position and
`is_root_task[i]` from the abi role while `walk_collection`
hard-rejects `root_index != 0`, so `RootTaskNotLowestOrder` was
unreachable and `validate_root_task_uniqueness`'s order leg could
never fire. The dependency adjacency built from the manifests'
required-dependency declarations fed `validate_acyclic` only --
the spawn loop `for (_, elf, entry) in resolved` installed raw
frame order, so a component's declared dependencies carried zero
launch-order semantics.

### Heal

A deterministic Kahn pass over `dep_slices` (smallest ready index
first) emits `launch_order` before the spawn phase, and the loop
installs `resolved[idx]` in that order -- a component's declared
dependencies always spawn before it. `validate_acyclic` already
proved the graph a DAG with every resolved target < count, so the
pass always emits all `count` indices; the `DependencyCycle` arm
is a defense-in-depth sentinel for a graph state the gate cannot
leave behind. A dep-free manifest emits frame order -- identical
behavior for today's real manifests. The `orders`/`is_root_task`
machinery stays verbatim as the shared validators' declared inputs
(the frozen verbatim pins keep those sites pinned); the honest
alternative (dropping the machinery) was not taken because the
validators remain wired preflight gates on the declared arrays.

## F-CMP-2 (n) -- registry retire on teardown

`BOOTED_COMPONENT_REGISTRY` was write-once-read-never:
`teardown_booted_component` / `rollback_spawned` never removed
entries, so the dead readers (`booted_component_by_name`,
`booted_component_by_thread`, `booted_component_count`) kept
returning torn-down components whose stale `thread_idx` /
`vspace_root` / `cspace_root` handles could alias recycled
scheduler/capability slots.

### Heal

`teardown_booted_component` now retires the component's entry
after the destroy doors: under the registry mutex it locates the
record by FULL-record match (`position(|c| c == booted)`) and
`swap_remove`s it. Full-record match matters -- a recycled
`thread_idx` alone can name a different live component, but the
exact (name, abi, handles, domain) tuple identifies this very
incarnation (the generation-carrying `cspace_root` forbids
stale-incarnation aliases). Teardown callers never hold the
registry lock, so the consult cannot self-deadlock.

## F-CMP-3 (n) -- ustar checksum + pax overrides

`find_file` gated on the ustar magic (`header[257..263] ==
USTAR_MAGIC`) only and skipped 'x'/'g' members as non-files --
a forged or bit-rotted member passed on magic alone, and
pax-named members bound under truncated 100-byte names.

### Heal

Every member now verifies the POSIX header checksum first: the
stored octal value (`header[148..156]`) must equal the unsigned
sum of the whole 512-byte header with the checksum field counted
as eight spaces (`header_checksum`, fail-closed `?`). 'x'/'g'
members are consumed by `pax_path_override` (POSIX
`<len> <key>=<value>\n` records): an 'x' member's `path=` record
overrides the very next member's name (consumed via
`pax_next.take()` whatever the member's typeflag), a 'g' member's
overrides every later member's name until replaced. A malformed
record set refuses the whole archive rather than binding a member
under its truncated field. The test-side tar builders
(`ustar::tests::header`, consumer's `tar_with`) emit real
checksums in the standard six-octal-digit + NUL + space layout;
GNU-tar `--format=ustar` archives carry real checksums, so the
gate is safe for production initramfs images.

## F-CMP-4 (n) -- `BootSet` Drop guard

The F-LD2-4 heal (rollback in the `install_booted_components`
refusal arm) is call-site-local: a `BootSet` dropped without an
explicit unwind re-entered the live+armed+orphaned class -- the
dead `consume_and_spawn` caller or any future arm between
consume and install.

### Heal

`BootSet` gains an `armed: Cell<bool>` flag (set at `new()`,
cleared by `rollback_spawned` -- interior mutability because the
`install_booted_components` refusal arm holds `&BootSet` and
`main.rs` is outside this lane's granted surfaces). The
cfg-gated `impl Drop for BootSet` re-runs `rollback_spawned` when
the flag stands: an explicit unwind followed by a drop is a
no-op, so the guard never re-tears the same handles (the
teardown doors are idempotent regardless -- every door is
`let _ =` or a non-propagating `if let Ok`).

## F-CMP-5 (n) -- diagnostic-class repairs

Two mislabels: `validate_component_count(0)` returned
`ManifestTruncated` for a structurally-complete input
(unreachable from the consume path -- collection.rs:55 already
refuses `count == 0` as `CountOverflow` -- but live as a shared
preflight gate for non-collection callers), and a 4-5 byte
collection frame refused `BadMagic` rather than a truncation
class.

### Heal

The zero arm now refuses `CountOverflow` -- the count class,
matching collection.rs:55 (`validate_component_count_rejects_zero`
updated). The frame gate splits: `bytes.len() < 6` refuses
`ManifestTruncated` before `bytes[0..4] != MANIFEST_MAGIC`
refuses `BadMagic`; the frozen combined-gate literal survives
verbatim in the Re-aim comment. `rejects_frame_without_manifest_magic`
is unchanged -- a 13-byte bad-magic frame still takes the BadMagic
arm.

## Ambient (disclosed) classes -- NOT healed here

- Frozen audit census cells go red on any heal lane:
  `r_audit_component`/`r_audit_component_parser`
  `census_re_derived_at_pin_point` + `lexical_spine_recount` and
  R0_14's `component/` + total cells drift by the heal legs
  (+225 kernel/src lines). Standard disclosed class -- recorded
  in the sidecar; the audit pins are never re-aimed.
- Pre-existing ambient reds at the fork (verified identical at
  `f69a382c6`): `r_comp_rev1` unwind-leg census (7 live vs 6
  pinned), `rev1_recount_mechanical` (kernel/src 175,683 vs
  161,421 pinned), `RIGHTS_ALL`/`vacuous BY DESIGN` narrative
  literals already absent, four `ledger_row_at_end` successor-admit
  rows (`w25-audit-tlb-liveness` landed after those pins),
  `r_audit_merge38` seccomp demand-band literal.
- `component/` census cells in R0_14 and sibling pins carry the
  same ambient drift class.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_corr_w25_component` (all green)
- `cargo test --lib r_audit_component` (defect_cmp_1..5 GREEN by real literals + non-defect still green; the four ambient census cells red by class)
- `bash tools/check-abi-freeze.sh` PASS
- `rustfmt --edition 2021` on `kernel/tests/r01a-host/src/r_corr_w25_component.rs` only
- marker scan `^(<{7}|>{7}|\|{7})` empty over the window
- US-ASCII on all added files + authored lines
