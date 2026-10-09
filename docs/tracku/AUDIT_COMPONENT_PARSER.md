# AUDIT: Component manifest parser/validator surface (w25-audit-component-parser)

- **Lane:** `w25-audit-component-parser`
- **Base:** `wave1/integration` @ `c6079fd3f1ad` (pin SHA `c6079fd3f`)
- **Scope:** `kernel/src/component/**` -- sealed source-manifest parser (`parse/`), validator
  (`validator.rs`), V2/V3 semantic validators (`validate/`), capability-request types, and every
  consumer that feeds parser output into capability minting / spawn decisions (`consumer.rs`,
  `collection.rs`, `ustar.rs`, `policy/`, plus the `main.rs` call site).
- **Method:** static read-only line-by-line audit; mechanism chains only, no hypothesis-as-bug;
  `kernel/src/**` untouched.
- **Input reality:** `manifest.vcmf` is fetched from the boot initramfs (`main.rs:1699`,
  `ustar::find_file`) -- a boot-time-supplied byte string, not a compile-time constant. Parser
  robustness therefore matters for input the kernel did not author. Frame payloads are
  additionally SHA-256 pinned (`PINNED_COMPONENT_HASHES`), which bounds *which binaries* can
  load but does not bound the manifest text itself.
- **Verdict:** `0C / 0M / 1m / 6n` -- seven findings, all conditional on the Phase-6 mint path
  being wired; nothing in the grammar/arithmetic layer is exploitable as-read.

## Severity legend

| Code | Meaning |
| ---- | ------- |
| C | Critical: directly exploitable or corrupts security invariants on realistic input |
| M | Major: exploitable under plausible conditions, or a security gate that does not gate |
| m | Minor: latent defect, wrong-direction default, or reachable-on-valid-input misbehavior |
| n | Nit/record: dead code, drift surface, diagnostic honesty, or disclosed-by-design gaps |

---

## F-CP-1 -- m: the only rights gate on the mint path is vacuous (`RIGHTS_ALL` parent)

**Site:** `kernel/src/component/consumer.rs:303` -- `validate_declared_grants(&parsed, RIGHTS_ALL)?;`
with `RIGHTS_ALL: u32 = 0x1F` at `consumer.rs:69`; the gate itself is
`validate_rights_subset` at `validator.rs:255` (`child & !parent != 0` => reject).

**Mechanism chain:**

1. A manifest declares `capability_requests = ["network:internet:tcp:listen",
   "filesystem:shared-data:read-write", "device:camera:exclusive",
   "compute:gpu:exclusive", ...]` -- every closed-class combination the grammar admits
   (`types/capability_request.rs` -- five classes, free-form segment values within charset).
2. `validate_capability_requests` (`validate/capability_request.rs`) checks only *local
   coherence*: service-request<=>required-dependency pairing, shared+exclusive conflicts,
   RO+RW-same-scope redundancy, exact duplicates. No check bounds the *kind or scope* of a
   request against any policy -- `filesystem:shared-data:read-write` is as admissible as
   `filesystem:component-data:read-only`.
3. `capability_request_to_rights` (`consumer.rs:157`) maps every request into a subset of
   `RIGHTS_READ | RIGHTS_WRITE` -- always <= `0x1F`.
4. `validate_declared_grants(&parsed, RIGHTS_ALL)` then asks "is each declared right a
   subset of the parent's rights?" with parent = `0x1F` -- the answer is tautologically yes
   for every request the parser can emit.

So the single rights-substrate gate in the consume chain can never fire. The code discloses
this at `consumer.rs:292-302` as F-COMP-1-3 ("kernel is parent with all rights", deferred
until a `DeriveFrom` call site exists) -- the defect is *latent*: the constant sits exactly
where a future delegation call will copy it, and any caller that reuses `RIGHTS_ALL`
inherits a vacuous check that looks like a real gate.

**Failure sequence (if inherited):** child component manifest declares maximal capability
set -> parse admits -> coherence validation passes -> `RIGHTS_ALL` parent gate passes -> mint
derives full rights for the child with no shrink step.

**Conditional-on-input note:** capability minting is not wired today -- requests are
validated then dropped (see F-CP-4), and manifests arrive via initramfs at boot. The
finding is a trap for the Phase-6 delegation lane, not a live privilege escalation.

**Fix direction:** thread the *actual* parent rights (or a manifest-visible ceiling) into
`validate_declared_grants` at the first delegation call site; rename or mark `RIGHTS_ALL`
so it cannot be pasted into a subset check.

## F-CP-2 -- n: `InternalInvariant` sentinel is reachable from valid input

**Sites:** `consumer.rs:434` (`ParsedSourceManifest::V1|V2` reaching
`resolve_binary_with_pins`), `consumer.rs:441` (V3 `SourceEntrypoint::Linux`), and the same
two arms at `consumer.rs:754` / `consumer.rs:827` in `consume_and_spawn` /
`consume_collection_and_spawn`.

A manifest that parses cleanly and passes every validator -- `manifest_version = "1.0"` or
`"2.0"`, or a V3 manifest with `kind = "linux_executable"` -- still reaches
`Err(ManifestError::InternalInvariant)` because the pin resolver is V3-native-only. The
codebase fixed this exact class elsewhere (F-17a: `ServiceDependencyRejected`,
`CapabilityRequestRejected` exist precisely so expected rejections don't wear the
internal-fault sentinel). Surfacing "internal invariant violated" for a well-formed
input is the same mislabeling the F-17a fix retired.

**Conditional:** V1/V2 manifests are accepted by the parser today (the dispatch exists at
`finish_document`), so the arm is reachable with a conforming file; `linux_executable` is a
valid `EntrypointKind` (`types/entrypoint.rs:44`).

## F-CP-3 -- n: consume-step diagnostics flatten every parse error to `ManifestTruncated`, and the post-parse version gate is dead

**Sites:** `consumer.rs:266` -- `parse_manifest_document_default(&manifest.bytes[4..])
.map_err(|_| ManifestError::ManifestTruncated)?` collapses all ~30 `ParseError` classes
(including `InputTooLarge`, where the input is too *long*) into `ManifestTruncated`;
`consumer.rs:274` -- `validate_manifest_version(version)?` re-checks a set the parser
already enforced at `finish_document`, so it can never fire (dead gate).

Two honesty/drift notes: (a) a 33 KiB manifest reports "truncated" -- the reason string
states the opposite of what happened, which matters when `[CM] rejected reason=...` is the
only boot diagnostic (`main.rs:1721`); (b) keeping two copies of the supported-version set
(one enforced, one dead) is a drift surface -- a future version bump could update the parser
and leave the dead gate disagreeing silently.

## F-CP-4 -- n: declared policy surface is parsed, validated, then discarded at BootSpec assembly

**Sites:** `consumer.rs:318-320` -- every spawned `ComponentEntry` is built with
`grants: CapGrantSet::new()` (always empty), `runtime: RuntimeSpec::default()`,
`isolation: IsolationPolicy::new(0)`, regardless of what the manifest declared. The
module itself flags this at `component_model.rs:19-20` ("the actual filling of
`CapGrantSet`, `RuntimeSpec`, and `IsolationPolicy` from parsed manifests ... [is]
deferred").

Every field the grammar admits as a bound -- `capability_requests`, `memory_limit_bytes`,
`cpu_limit_millicores`, `storage_limit_bytes`, `provided_services`,
`required_dependencies` -- is parsed, bounds-checked, coherence-validated, and then never
copied into the object the spawn path records. Direction is fail-closed today (a manifest
cannot *gain* privileges by declaring them; it simply gains nothing), but the declaration
surface is dead semantics: a manifest that believes it has bounded itself has bounded
nothing, and a fix lane that wires these fields will discover the validated data has no
type-level continuity into the entry (fields are re-derived, not threaded).

**Fix direction:** when the Phase-6 mint lands, the validated request list must reach
`CapGrantSet` -- today there is no plumbing at all, so "validated" and "consumed" are
different data.

## F-CP-5 -- n: aggregate validators exist but are unwired; consumer open-codes its own copies

**Sites:** `validator.rs:214` `validate_acyclic` (recursive `fn dfs`, depth <= 32),
`:196` `validate_name_uniqueness`, `:169` `validate_root_task_uniqueness`,
`:267` `validate_memory_quota`, `:289` `validate_ipc_allowlist_consistency` -- none are
called outside their own tests. Meanwhile `consume_collection_and_spawn` re-implements
dedupe (`seen_names` array, `consumer.rs:842`) and root counting open-coded.

Two drift consequences: (a) the O(n^2) `seen_names` dedupe and `validate_name_uniqueness`
must agree forever but share no code -- they currently do (both byte-exact on the id);
(b) `validate_acyclic`'s recursion is *dead* surface -- if it is ever wired, its depth bound
is `MAX_COMPONENTS` (32) which is safe, but nothing today exercises it on the consume path,
so its bound is untested in situ.

## F-CP-6 -- n: `capability_request_to_rights` ignores the access qualifiers it was given

**Site:** `consumer.rs:157-176`. `NetworkOperation::Listen => RIGHTS_READ` while
`Connect => RIGHTS_READ|RIGHTS_WRITE` (`:165-166`) -- a passive listener (the more sensitive
of the two operations) maps to *fewer* rights than an outbound dialer. `DeviceAccess::Shared
| Exclusive` both -> R|W (`:169`) and `ComputeAccess::Shared | Exclusive` both -> R|W
(`:175`): the exclusivity qualifier the validator carefully conflicts-checks makes zero
difference to the derived rights. `ServiceOperation::Invoke | Subscribe` both -> R
(`:172`).

The mapping is a stub shaped like a policy: rights bits exist only to feed the (vacuous,
F-CP-1) subset check, so the asymmetry is harmless today -- but any fix lane that wires the
mint should not inherit `listen < connect`.

## F-CP-7 -- n: ustar `find_file` early-EoA and first-match semantics

**Site:** `ustar.rs:43-45` -- `header[0] == 0 && header[1] == 0` terminates the walk; a
512-byte block starting with two NULs is end-of-archive. Combined with first-match name
resolution (`:60`), a crafted initramfs can (a) shadow the pinned `manifest.vcmf` / ELF
member behind a fake-EoA block -- the member becomes "absent" (fail-closed
`InitramfsFileAbsent`, availability only); or (b) front-run a same-named decoy member --
content is SHA-256 pinned so the decoy fails `HashMismatch` (fail-closed). Both directions
fail closed; the n is that "first NUL-byte pair" is weaker than the real tar EoA rule (two
*full* 512-zero blocks), so a member whose name field is merely zero-prefixed ends the
archive early. Reachable only to whoever authors the initramfs.

---

## Honest negatives (verified clean)

| # | Check | Result |
| - | ----- | ------ |
| HN-1 | `seen_names[seen_count]` write (`consumer.rs:842`) before `validate_component_count` (`:850`) | Safe: `walk_collection` caps `count <= MAX_COMPONENTS` (`collection.rs:55`), so `seen_count <= 31` at write time; `resolved` is `HVec<_, MAX_COMPONENTS>` making a 33rd frame unrepresentable. |
| HN-2 | `ustar.rs` octal/`size+511` arithmetic | `(size + 511) & !511` at `:65` cannot overflow in practice -- `data_end = data_off.checked_add(size)` and `data_end > archive.len() -> None` run first, so `size <= archive.len()` is proven before the pad. |
| HN-3 | Multiline array elements don't call `count_statement` | Element lines bypass the statement counter, but each array is hard-capped by `MAX_PROVIDED_SERVICES` (16) / `MAX_REQUIRED_DEPENDENCIES` (32) / `MAX_CAPABILITY_REQUESTS` (32); line cap (512/1024) still bounds bytes. Bounded both ways. |
| HN-4 | `capability_segments` count is `u8::saturating_add` | >254 colons saturates at 255, still `!= expected` (3 or 4) -> error. Saturation can't wrap into a valid count. |
| HN-5 | u16 column / u32 offset truncation in `SourceLocation` | Line cap (1024 hard) keeps columns < 2^16; source cap (32 768) keeps offsets < 2^32. Proven by the caps. |
| HN-6 | Integer grammar | `parse_digits_u32/u64` use `checked_mul`/`checked_add` per digit; sign, `0x/0o/0b`, `_`, `.`, `e`, and leading zeros all rejected -- single canonical form, no ambiguity. |
| HN-7 | String/table grammar | Strings are single-line basic with no escapes (or `'` literal); `[[` -> `ArrayOfTables`, dotted table -> `UnknownTable`, duplicate keys/fields/tables -> `DuplicateField`/`TableRedefined`; no case folding (exact lowercase match); bare CR -> `InvalidLineEnding`; UTF-8 BOM -> invalid key. Grammar ambiguity: none found. |
| HN-8 | Partial-consume / staged effects | `consume_collection_and_spawn` preflight-validates and pin-verifies *all* frames before any spawn; per-component `unwind_spawn`/`teardown_booted_component`/`rollback_spawned` unwind staged state; no caps/objects persist across a mid-parse error (disclosed heals F-COMP-1-1 / F-COMP-REV-1-3). |
| HN-9 | Hash pinning | `PINNED_COMPONENT_HASHES` (5 entries) + SHA-256 + constant-time `verify_hash_match`: a manifest alone cannot introduce unlisted binary identity; wrong bytes fail closed. |
| HN-10 | Parser recursion | None -- `scan` is iterative; the only recursion in the surface (`validate_acyclic`'s dfs) is depth-bounded <= 32 and currently unwired (F-CP-5). |
| HN-11 | `count_statement` / `statements` u16 | `MAX_STATEMENTS` hard 32 << u16::MAX; `MAX_SOURCE_BYTES` hard 32 768; `MAX_LINE_BYTES` hard 1024 -- `ParseLimits::new` rejects zero/over-hard. |
| HN-12 | Entrypoint charset | `is_bare_key` lowercase-first + `[a-z0-9_-]`; `NativeSymbol` `[A-Za-z0-9_]`; `LinuxGuestExecutable` <= 192 bytes (`MAX_LINUX_EXECUTABLE_BYTES`). No case-fold ambiguity. |

## Coverage / limitations

Deep walk (every line read): `parse/{parser,error,limits,mod}.rs` (2 999 lines),
`validator.rs` (551), `consumer.rs` (1 443), `collection.rs` (241), `ustar.rs` (122),
`policy/mod.rs` (205), `validate/{manifest_v3,capability_request,service_dependency,
manifest_v2,mod}.rs` + tests (1 879), `types/{capability_request,service_dependency,
source_manifest*,id,entrypoint,version,limits,component_model,error,mod}.rs` + tests
(~4 500) -- total ~ 12 346 lines across 32 files (the parse->validate->consume spine).

Enumerated only (existence + panic/unwrap/recursion grep, not line-read):
`canonical/*` (11 files -- manifest *writer*/fingerprint, outbound direction),
`lifecycle/{mod,revision_delta}.rs` (state machine), `update_assessment/*` (5 files),
`types/{display_name,capability,architecture,backend,dependency}.rs` -- 26 files,
~ 5 700 lines. These don't accept raw manifest text; findings there would need a separate
lane on the canonical-encoding surface.

Not covered: `loader/elf.rs` ELF parsing (separate surface, flagged at `elf.rs:83` for the
component stack band), and the runtime behavior of spawned threads (out of scope: audit is
of parse/validate/mint).

## Recommended fix order

1. **F-CP-1** (m) -- before any `DeriveFrom`/delegation lane: thread real parent rights,
   delete the `RIGHTS_ALL` call site.
2. **F-CP-4** (n) -- wire validated declarations into `ComponentEntry` when the mint lands;
   today nothing carries them.
3. **F-CP-2** (n) -- replace `InternalInvariant` arms reachable from valid input with typed
   rejections (`UnsupportedVersion`/`UnsupportedEntrypoint` style), per the F-17a pattern.
4. **F-CP-3** (n) -- map `ParseError` classes to distinct `ManifestError` variants (at least
   `InputTooLarge` vs `ManifestTruncated`); delete the dead post-parse version gate.
5. **F-CP-5** (n) -- either call the aggregate validators or delete them; keep one
   implementation of dedupe/root/count.
6. **F-CP-6** (n) -- revisit `capability_request_to_rights` asymmetries when the mint is
   real (listen >= connect; exclusive > shared).
7. **F-CP-7** (n) -- tighten ustar EoA to two full zero blocks if the initramfs is ever
   assembler-adversarial.

## Gates

- `rustfmt --edition 2021` on authored files: clean.
- Pin module: `r_audit_component_parser` -- see `kernel/tests/r01a-host/src/`.
- `kernel/src/**`: untouched (audit-only contract honored).
