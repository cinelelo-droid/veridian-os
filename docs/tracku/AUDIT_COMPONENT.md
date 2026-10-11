# AUDIT_COMPONENT -- w25-audit-component

Record-only deep hostile static audit of the component lifecycle
surface: `kernel/src/component/` plus the install/spawn/teardown legs
in `kernel/src/main.rs`. Pinned at the lane's own fork base
`f36095297` (the `wave1-integration` tip the lane rides on; the
audited SHA is the pinned base itself, the window above it is
records-only). This surface had never been deep-audited: the loader
audits touched only the ustar consult paths, and the
w25-audit-component-parser lane covered the manifest
parse->validate->consume spine (F-CP-1..7, all MERGED). This lane
covers the runtime/lifecycle surface proper.

## Verdict

**0c / 0M / 0m / 5n** -- F-CMP-1..5 below. The live boot path
(ustar member -> collection frames -> per-frame parse/validate ->
aggregate validators -> atomic spawn loop -> registry install) is
well-healed by four prior waves (F-CP-1..7, F-LS-1..5, F-LD-1..5,
F-LD2-1..5, F-COMP-1-1, F-COMP-REV-1-3); what remains is dormant /
dead-by-construction / diagnostic-drift class.

## Deep-walk spine (7 files, 4,361 lines)

| File | Lines | Role |
|------|-------|------|
| `kernel/src/component/consumer.rs` | 1,809 | BootSet/BootedComponent, consume+spawn paths, registry, spawn_component, unwind_spawn, teardown, rollback |
| `kernel/src/component/lifecycle/revision_delta.rs` | 1,001 | revision delta model |
| `kernel/src/component/validator.rs` | 575 | aggregate validators |
| `kernel/src/component/lifecycle/mod.rs` | 354 | lifecycle transition table |
| `kernel/src/component/collection.rs` | 241 | VCMF collection walker |
| `kernel/src/component/policy/mod.rs` | 205 | policy projection |
| `kernel/src/component/ustar.rs` | 176 | ustar member walker |

Boundary-consulted (not line-counted): `kernel/src/main.rs`
component legs (~1874-2041), `kernel/src/component/parse/{mod,limits,parser.rs}` (untrusted-input arithmetic spots), `types/{component_model,id,service_dependency,capability_request}.rs`, `validate/{service_dependency,manifest_v2,manifest_v3}.rs`, `mm/vmm.rs` (`destroy_vspace`, `vspace_generation_of`), `cap/space.rs` (`destroy_cspace_handle`), `sched/scheduler.rs` (`create_user_thread` signature), `canonical/*`, `update_assessment/*`.

## Findings

### F-CMP-1 (n) -- order/phase machinery dead by construction

`consumer.rs:1045-1054` synthesizes `orders[i] = i as u32` and
`is_root_task[i]` from frame position while `walk_collection`
(collection.rs:62-64) hard-rejects any `root_index != 0`. The
`RootTaskNotLowestOrder` arm of `validate_root_task_uniqueness`
(validator.rs:193) is therefore unreachable on every production
input, and the dependency adjacency built at :1063-1104 is consumed
by `validate_acyclic` alone -- declared component-dependency order
never consults launch order (`for (_, elf, entry) in resolved` at
:1112 spawns in raw frame order). Reachable trace: a collection
declaring `component:B` in frame i < frame(B) still spawns frame i
first; the acyclicity check passes yet the declared order is
silently unenforced (unobservable today only because all threads
arm pre-scheduler at main.rs:~2059).

Healed shape: the spawn loop iterates a dependency-derived launch
order (a `topo`/`launch_order` step consults `dep_slices` before
`spawn_component`), or the `orders` synthesis is replaced by a
declared order.

### F-CMP-2 (n) -- registry write-once-read-never, no retire path

`BOOTED_COMPONENT_REGISTRY` installs once (consumer.rs:152-158) and
nothing ever removes an entry: `teardown_booted_component`
(:911-928) and `rollback_spawned` (:941-945) destroy the
thread/cspace/vspace but leave the registry record behind.
`booted_component_by_name` (:171-178) and `booted_component_by_thread`
(:182-190) keep returning torn-down components whose `thread_idx`
can alias a recycled scheduler slot, and no remove API exists for
the F-LS-5 "lifecycle ops anchor on these handles" intent. All
three readers have zero callers today -- dormant surface; the
defect is the missing retire contract that a future lifecycle op
would silently need.

Healed shape: a registry retire/removal happens under the teardown
arm (`BOOTED_COMPONENT_REGISTRY` appears inside
`teardown_booted_component` or `rollback_spawned`).

### F-CMP-3 (n) -- ustar header checksum + pax headers unhandled

`find_file` gates on the ustar magic only (ustar.rs:127-136
`header[257..263] != USTAR_MAGIC`); the POSIX header checksum field
(bytes 148-156) is never consulted, so a corrupted/garbage header
field that preserves the magic is trusted as written. Typeflags
'x'/'g' (pax extended headers) are skipped as non-files
(:145-192): a member whose true name lives in a pax extension
binds under its truncated 100-byte `header[0..100]` name -- a
name-mangling divergence reachable on attacker-adjacent initramfs
bytes. Contained downstream (pin-hash gates executable identity;
collection parse bounds the manifest), hence n.

Healed shape: the checksum field is verified (`header[148` or
`checksum` appears in `find_file`), or pax members are refused
explicitly.

<!-- Re-aim (corr-w25-acrev): F-AC-REV-1 -- this section's cites
were re-pointed to the healed live positions: the magic gate +
POSIX checksum consult at ustar.rs:127-136, the typeflag dispatch
(pax 'x'/'g' consumed via `pax_path_override`) + member binding +
advance loop at ustar.rs:145-192. -->

### F-CMP-4 (n) -- BootSet has no Drop guard

`BootSet` (consumer.rs:117-139) is a plain fixed-capacity container
with no `Drop` impl: the F-LD2-4 heal (rollback in the
install-refusal arm, main.rs:1945) is call-site-local. Any future
caller that early-returns holding an armed `BootSet` -- the
already-dead `consume_and_spawn` (:952-973) is the standing
example -- re-enters the live+armed+orphaned component class
(teardown never runs, registry never sees them).

Healed shape: `impl Drop for BootSet` rolls back any still-armed
components (or the type statically forces hand-off through
install/rollback).

### F-CMP-5 (n) -- diagnostic-class drift at two new sites

`validate_component_count(0)` returns `ManifestTruncated`
(validator.rs:167-170) for a structurally complete empty manifest --
the wrong class (the arm is production-dead anyway: collection.rs:55
rejects `count == 0` as `CountOverflow` first). A 4-5 byte frame is
refused `BadMagic` rather than a truncation class (collection.rs:103-108
`bytes.len() < 6 || bytes[0..4] != MANIFEST_MAGIC`). Same F-CP-3
diagnostic-flattening class at sites the parser lane did not cover.

Healed shape: the count==0 arm is removed or reclassed, and the
short-frame arm reports a truncation class.

<!-- Re-aim (corr-w25-acrev): F-AC-REV-1 -- this section's cites
were re-pointed to the healed live positions: the count==0 arm at
validator.rs:167-170, the split frame gate (`bytes.len() < 6` ->
`ManifestTruncated` ahead of the magic compare -> `BadMagic`) at
collection.rs:103-108. -->

## Honest negatives (verified, not findings)

- `spawn_component` commits in strict order (vspace -> cspace ->
  vspace-record -> stack frames -> mappings -> ELF -> thread) with
  `unwind_spawn` on every Err arm after commit starts; the
  `DeclaredPolicyUnimplementable` gate fires BEFORE any allocation.
- `consume_collection_and_spawn` preflights resolve+pins every
  frame before the first spawn; push-failure and Err arms roll back
  the whole spawned prefix (`rollback_spawned`).
- `teardown_booted_component`'s cspace-before-vspace order vs
  `unwind_spawn`'s vspace-before-cspace is safe: vspace records are
  kernel-side bookkeeping keyed phys+generation, not cascaded by
  `destroy_cspace_handle` (vmm.rs:2502-2795).
- `install_booted_components` refusal now unwinds the armed set via
  `rollback_spawned` (main.rs:1945) -- the F-LD2-4 heal verified
  real; all spawn runs pre-scheduler so no armed thread can observe
  the rollback.
- `unwind_spawn` frees the unmapped stack-frame tail individually
  and lets `destroy_vspace` drain the mapped prefix -- no double
  free, no leak.
- ustar `parse_octal` checked_mul/add is sound; zero-block skip,
  dup-name refusal, F-LD2-5 `prefix_len == 0` gate, and
  `(size + 511) & !511` advance all verified.
- `walk_collection` offset table: strictly-increasing, `>=
  table_end`, `<= file.len()`; `table_end = HEADER_LEN + count*4`
  bounded (count <= 32).
- lifecycle transition table is closed (14 legal pairs; Removed
  refused on Running; generation checked_add); revision_delta
  provided/required counting is u8-bounded and kind-exact.
- `project_validated_component_request_v1` index writes are bounded
  by MAX_PROVIDED_SERVICES/MAX_REQUIRED_DEPENDENCIES/MAX_CAPABILITY_REQUESTS.
- `validate_memory_quota`/`validate_ipc_allowlist_consistency`
  unwired state is documented-intentional at consumer.rs:1037-1042
  (no consume-path datum) -- not a defect.
- Registry identity labels (`component_id`, display name) are
  attacker-asserted by design: pins bind entrypoint->binary, never
  id->binary; disclosed as a provenance posture, contained by the
  dead lookup surface (F-CMP-2 covers the live hazard).
- `validate_manifest_v2` -> `ServiceDependencyRejected` flattening
  preserves the rejection class (V2 rejections are all
  service-dependency class).

## Coverage / limitations

Deep-walked the 7-file spine plus every enumerated defect class;
boundary reads on parser/types/validate/canonical/update_assessment
targeted untrusted-input arithmetic, bounds, and deny-by-default
posture. `lifecycle/*`, `policy/*`, `canonical/*`,
`update_assessment/*`, and the registry lookup fns have zero
callers outside `component/` (verified by call-site grep) --
findings there would need a reachability argument, so the dormant
surfaces got posture verification, not defect hunting. No runtime
fuzzing; all claims are static with file:line cites.

## Recommended fix order

F-CMP-2 (registry retire contract -- blocks any future lifecycle
op), F-CMP-1 (launch-order semantics before ordering ever becomes
load-bearing), F-CMP-4 (Drop guard, one-line defense-in-depth),
F-CMP-3 (ustar checksum/pax), F-CMP-5 (diagnostic classes).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_audit_component` (non-defect tests green; `defect_cmp_*` armed-RED by design)
- `bash tools/check-abi-freeze.sh` PASS
- `rustfmt --edition 2021` on `kernel/tests/r01a-host/src/r_audit_component.rs` only
- marker scan `^(<{7}|>{7}|\|{7})` empty over the window
- US-ASCII on all added files

## Corrective addendum (corr-w25-component)

Lane `corr-w25-component` healed all five `n` findings at the
audit merge tip `f69a382c6`; the armed `defect_cmp_1..5` pins
flip green via real literals. Per-finding closures:

| ID | Heal | Status |
|----|------|--------|
| F-CMP-1 | CLOSED | Dependency-derived launch order: a deterministic Kahn pass over `dep_slices` emits `launch_order` and the spawn loop installs `resolved[idx]` in that order -- declared dependencies spawn first; dep-free manifests emit frame order identically. `orders`/`is_root_task` stay verbatim as the shared validators' declared inputs. |
| F-CMP-2 | CLOSED | `teardown_booted_component` retires the registry entry under the mutex by full-record match + `swap_remove` -- stale handles can no longer alias recycled slots; no lock held by teardown callers, so no self-deadlock. |
| F-CMP-3 | CLOSED | `find_file` verifies the POSIX header checksum (`header[148..156]` as-space-adjusted byte sum) on every member and consumes pax 'x'/'g' `path=` overrides -- 'x' binds the next member, 'g' every later member; malformed record sets refuse the archive. |
| F-CMP-4 | CLOSED | `impl Drop for BootSet` re-runs `rollback_spawned` while `armed` stands (Cell flag cleared by the explicit unwind) -- a dropped armed set unwinds once, never twice, never orphans. |
| F-CMP-5 | CLOSED | `validate_component_count(0)` refuses `CountOverflow` (count class, matching collection.rs:55); the collection frame gate splits `bytes.len() < 6` -> `ManifestTruncated` from the magic compare -> `BadMagic`. |

Frozen-surface discipline: zero edits to this doc's findings,
the `r_audit_component`/`r_audit_component_parser` pins, prior
finding texts, or sibling evidence dirs; ambient census drift
(R0_14 component/ + total cells, pin-time census cells, the
`unwind_spawn(` leg census, RIGHTS_ALL/`vacuous BY DESIGN`
narrative literals, successor-admit ledger rows) is the
disclosed class recorded in `kernel/logs/solo-integration/
corr-component.cmd.txt`, not re-aimed.
