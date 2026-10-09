# FIX: w25-fix-component-parser (fix/kernel-src)

Lane `w25-fix-component-parser`, branch `lane/w25-fix-component-parser`
off `origin/wave1/integration` tip `aa399115d` (the merge of the audit
record, PR #752). Heals F-CP-1..7 of `w25-audit-component-parser`
(`docs/tracku/AUDIT_COMPONENT_PARSER.md`; findings rows under
`### audit-component-parser` in `docs/tracku/AUDIT_FINDINGS.md`). All
seven findings were latent -- the Phase-6 mint leg is not wired yet --
but the defects are real for the future call site, so the heal lands
now. Grant: `kernel/src/component/*` only (consumer.rs, validator.rs,
ustar.rs, types/component_model.rs). `AUDIT_FINDINGS.md` and the
`r_audit_component_parser` defect pins are untouched -- the integrator
re-aims them post-merge; the flips are expected-red by design.

## F-CP-1 (m) -- vacuous declared-grants gate

**Before:** `validate_and_build_spec_with_abi` called
`validate_declared_grants(&parsed, RIGHTS_ALL)` (consumer.rs:303).
`RIGHTS_ALL` is definitionally total, so `child & !parent` was
structurally zero: every declared capability request -- including the
broker-reserved closed classes the schema defers (internet listen,
shared-data read-write, exclusive device/compute) -- passed the
declaration-time bounds check unchecked.

**After:** `validate_declared_grants` takes
`parent_rights_ceiling: fn(&CapabilityRequest) -> u32` and checks each
declared request against that request's ceiling. The consume path
passes `boot_parent_rights_ceiling`: open classes draw up to
READ|WRITE; the closed classes bound to zero, so a manifest can no
longer declare ambient authority the schema reserves for the platform
broker (internet+Listen, SharedData+ReadWrite, Exclusive device,
Exclusive compute). `RIGHTS_ALL` is deleted.

## F-CP-2 -- `InternalInvariant` reachable from valid input

**Before:** `resolve_binary_with_pins` returned
`ManifestError::InternalInvariant` for valid V1/V2 manifests (no
entrypoint field) and for linux entrypoints (consumer.rs:434,441);
`consume_and_spawn`/`consume_collection_and_spawn` carried matching
`_ =>` sentinel arms on the component_id re-match (:754,:827).

**After:** new typed variant `ManifestError::UnsupportedEntrypoint`
(reason `cm-unsupported-entrypoint`) covers both arms in
`resolve_binary_with_pins`. The name-extraction legs are gone
entirely: the shared core builds `entry.identity` for every schema
variant, and `spawn_component` names the component from
`spec.identity` -- there is nothing left to fail on. The genuine
kernel-internal `InternalInvariant` sites inside `mod spawn` are
unchanged (they guard real spawn legs).

## F-CP-3 -- parse diagnostics flattened to `ManifestTruncated`

**Before:** the bounded-parser rejection mapped to
`ManifestError::ManifestTruncated` via `map_err(|_| ...)` (:266),
collapsing ~30 `ParseError` classes (bad syntax, unknown field,
duplicate table, oversized input) into "truncated", and a dead
post-parse `validate_manifest_version(version)` gate (:274) sat
behind a parse step that already rejected unsupported versions.

**After:** `map_parse_error` classifies honestly: size-class kinds
(InputTooLarge/LineTooLong/TooManyStatements) -> new
`ManifestError::ManifestTooLarge` (`cm-manifest-too-large`);
UnsupportedManifestVersion -> `UnsupportedVersion`;
truncation-shaped kinds (MissingField, UnterminatedString,
ArrayUnterminated) -> `ManifestTruncated`; everything else -> new
`ManifestError::ManifestMalformed` (`cm-manifest-malformed`). The
dead version gate is deleted. The same map feeds the collection
dep-pass re-parse.

## F-CP-4 -- declared policy discarded at BootSpec assembly

**Before:** capability_requests, memory/cpu/storage limits, and
isolation were parsed and validated, then the assembled
`ComponentEntry` got `CapGrantSet::new()`, `RuntimeSpec::default()`,
`IsolationPolicy::new(0)` (consumer.rs:318-320) -- every component
carried empty grants, no limits, and the shared null domain.

**After:** the entry wires the declared values. `declared_cap_grants`
mints a `CapGrant` per request (`rights` from the healed F-CP-6 map,
`class` from `req.class()`); `declared_runtime_spec` carries the
declared `memory_limit`/`cpu_limit`/`storage_limit` on new
`RuntimeSpec` fields (the sched/loader fields -- priority, stack,
entry point -- stay at defaults, the schema does not declare them);
`declared_isolation_policy` derives a stable nonzero domain per
component id (FNV-1a fold, biased to 1..) instead of domain 0. The
spawn leg consumes the entry: `spawn_component(elf, spec)` takes the
`ComponentEntry` (name and abi consumed today). The Phase-6 mint leg
reads `spec.grants`/`spec.runtime`/`spec.isolation` from the same
entry -- the values travel instead of being dropped.

## F-CP-5 -- aggregate validators lived only in tests

**Before:** `consume_collection_and_spawn` open-coded a
`seen_names`/`seen_count` duplicate-name scan and a `root_count`
counter; `validator.rs`'s `validate_name_uniqueness`,
`validate_root_task_uniqueness`, `validate_acyclic`,
`validate_memory_quota`, and `validate_ipc_allowlist_consistency`
ran in unit tests only.

**After:** the open-coded legs are deleted and the shared validators
run in the consume path: `validate_root_task_uniqueness` over
(abi.role == RootTask, frame order), `validate_name_uniqueness` over
`entry.identity.name_bytes()`, and `validate_acyclic` over a
component-kind adjacency re-parsed per frame (a service-kind
requirement is an interface edge, not a component edge; a
component-kind target naming no sibling is encoded as `count`, which
the validator maps to `DanglingGrant`). `validate_memory_quota` and
`validate_ipc_allowlist_consistency` stay unwired and the deferral is
documented in place: the former needs the boot untyped pool size
(not a consume-path datum) and the latter needs an ipc_allowlist
schema field no manifest version declares today.

## F-CP-6 -- `capability_request_to_rights` ignored access qualifiers

**Before:** `DeviceAccess::Shared | Exclusive` and
`ComputeAccess::Shared | Exclusive` both mapped to R|W, and
`ServiceOperation::Invoke | Subscribe` both mapped to R -- the
map was a stub shaped like a policy: identical outcomes for
qualitatively different access.

**After:** the map reads the qualifiers. Listen ->
`RIGHTS_LISTEN` (a named receive-only constant, `= RIGHTS_READ`:
the listen asymmetry is deliberate policy, not a stub); Connect ->
R|W. Device and Compute: Shared -> R, Exclusive -> R|W. Service:
Invoke -> R|W (writes a request, reads the reply), Subscribe -> R
(receive-only). Filesystem unchanged (ReadOnly -> R, ReadWrite ->
R|W).

## F-CP-7 -- ustar `find_file` early-EoA + first-match

**Before:** `find_file` halted the scan at `header[0] == 0 &&
header[1] == 0` -- a two-byte probe that both stopped early on an
EoA marker and would never see members written after one (ustar.rs:43)
-- and returned the first same-named member (:60), silently picking
one of an ambiguous pair.

**After:** the scan walks the whole archive. A fully-zero block is an
end-of-archive marker, not an entry: it is skipped and the scan
continues, so a member after an early marker still resolves. A pinned
name seen twice on regular files is ambiguous and fails closed
(`None`). The bounds literals (`data_end > archive.len()`, the padded
advance) are unchanged.

## Scope

`kernel/src/component/consumer.rs`, `kernel/src/component/validator.rs`,
`kernel/src/component/ustar.rs`,
`kernel/src/component/types/component_model.rs`. Zero bytes outside
`kernel/src/component/*`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<isolated> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_fix_w25_component_parser`
- `cargo check -p veridian-kernel --target x86_64-unknown-none`
  (also run `--features component-manifest` so the gated spawn path
  compiles)
- `bash tools/check-abi-freeze.sh`
- rustfmt + US-ASCII on authored files

Verbatim tails: `kernel/logs/solo-integration/fix-component-parser.cmd.txt`.
Evidence: `kernel/logs/fix-component-parser/`.
