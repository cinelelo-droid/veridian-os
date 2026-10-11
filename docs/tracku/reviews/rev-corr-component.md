# rev-corr-component -- hostile re-verification of the corr-w25-component merge

**VERDICT: SOUND -- 0c/0M/0m/0n.** Merge identity byte-clean, all five
heals re-derived REAL against live `kernel/src/component/` (never
trusted records), union junctions keep-both, ledger canonical with
text-verbatim MERGED flips, markers empty, ambient census drift fully
attributable to successor admits. Zero findings minted --
AUDIT_FINDINGS.md untouched.

- Merge under review: `17d0026e8` (PR #861; parents `bd3ec54e3`
  integration tip / `5682e1943` corr lane tip; merge-base `f69a382c6`
  = the lane's own fork, the w25-audit-component merge #858).
- Review tip: `3f52ba61b` (two merges on: `92e985dd4`
  corr-w25-virtio #862, `3f52ba61b` rev-audit-component #863).
- Scope: corrective healing the five `n` OPEN findings of
  w25-audit-component against `kernel/src/component/` (consumer /
  ustar / validator / collection). Verified by re-derivation.

## Merge identity

Two-parent graft, parents exactly as disclosed:

```
git rev-list --parents -n 1 17d0026e8
  17d0026e85ef... bd3ec54e38ea... 5682e1943de1...
git merge-base bd3ec54e3 5682e1943 -> f69a382c6f63b... (= lane fork)
```

`kernel/src` deltas:

- P1 (`bd3ec54e3`) -> merge: exactly `collection.rs`, `consumer.rs`,
  `ustar.rs`, `validator.rs` -- the disclosed heal set, nothing else.
- P2 (`5682e1943`) -> merge: EMPTY -- the heals reached the merge
  byte-intact from the lane tip (blob-identical for all four files,
  plus `CORR_W25_COMPONENT.md`, `r_corr_w25_component.rs`, the
  sidecar, and every evidence receipt).
- Lane window (`f69a382c6..5682e1943`): the same four files -- the
  heal is lane work unioned in, not an integrator edit.

## F-CMP-1 (n) -- launch order is dependency-derived

Re-derived live in `kernel/src/component/consumer.rs`:

```
validate_acyclic(&dep_slices[..count])?            // DAG gate first
let mut launch_order = [0usize; MAX_COMPONENTS];   // Kahn pass
  indegree[i] += 1 for each &dep in dep_slices[i]
  pick = smallest un-emitted i with indegree[i] == 0
  pick == count -> ManifestError::DependencyCycle  // sentinel
  indegree[j] -= 1 for un-emitted j containing pick
for &idx in launch_order[..order_len].iter()       // spawn loop
  let (_, elf, entry) = resolved[idx].clone();
```

Declared dependencies spawn before dependents (smallest ready index
first); dep-free manifests emit frame order identically. The dead
`orders[i] = i as u32` machinery did not re-enter. REAL.

## F-CMP-2 (n) -- teardown retires the registry entry

`teardown_booted_component` (consumer.rs) now consults the registry
under the mutex after the three door teardowns:

```rust
let mut registry = BOOTED_COMPONENT_REGISTRY.lock();
if let Some(set) = registry.as_mut() {
    if let Some(at) = set.components.iter().position(|c| c == booted) {
        set.components.swap_remove(at);
    }
}
```

Full-record match (`c == booted` over name/abi/handles/domain -- a
recycled `thread_idx` alone can never name the wrong live component),
`swap_remove` retires the entry, callers never hold the mutex so the
consult cannot self-deadlock, and a no-match (uninstalled/standalone
set) is a no-op. REAL.

## F-CMP-3 (n) -- ustar checksum + pax headers

`find_file` (kernel/src/component/ustar.rs), gate order verified:

```
&header[257..263] != USTAR_MAGIC            -> refuse  (magic)
parse_octal(&header[148..156])? != checksum -> refuse  (checksum,
  unsigned byte sum, field counted as eight spaces)
let size = parse_octal(&header[124..136])?           (size trusted
  only after integrity)
typeflag == b'x' || b'g' -> pax_path_override(payload)? (malformed
  record refuses the archive)
  'x' -> pax_next = override_path (binds next member via take())
  'g' -> pax_global = override_path (binds every later member)
else member_name = pending.or(pax_global) else header name
```

Honest negatives intact: zero-block skip, `if found.is_some()`,
`padded = (size + 511) & !511`, `prefix_len == 0` (a pax override
never widens the prefix gate -- the refused corner fails closed).
REAL.

## F-CMP-4 (n) -- BootSet Drop guard

```rust
#[cfg(all(target_os = "none", feature = "component-manifest"))]
impl Drop for BootSet {
    fn drop(&mut self) {
        if self.armed.get() {
            rollback_spawned(self);
        }
    }
}
```

`armed` inits `Cell::new(true)`; `rollback_spawned` runs the per-
component teardown then `set.armed.set(false)` -- an explicit unwind
followed by a drop is a no-op, so the guard never tears the same
handles down twice (teardown doors are idempotent regardless). The
impl is cfg-gated to the kernel posture, as disclosed. REAL.

## F-CMP-5 (n) -- diagnostic-class split

- `validate_component_count` (validator.rs): the function window
  carries `ManifestError::CountOverflow` and zero
  `ManifestTruncated` -- count==0 refuses the count class, matching
  collection.rs:55's outer gate.
- `walk_collection` (collection.rs): `if bytes.len() < 6` refuses
  `ManifestTruncated` strictly before `if bytes[0..4] !=
  MANIFEST_MAGIC` refuses `BadMagic` -- the 4-5 byte frame is a
  truncation again, not bad magic.
- The frozen combined-gate literal `bytes.len() < 6 || bytes[0..4]
  != MANIFEST_MAGIC` survives verbatim in the gate comment, so the
  audit pin's `defective_sites_verbatim_at_pin` stays green by
  construction.

REAL. `defect_cmp_1..5` all green via real literals (verified live;
lane receipt `defect-flips.txt` shows the same 5/5 flip, red at
base `f69a382c6` -> ok at lane head).

## F-AC-REV-3 -- confirmed standing (NOT re-minted)

The rev-audit-component finding alleges the armed defect pins
under-cover their declared heals. Re-derived TRUE:

- `defect_cmp_3_ustar_checksum_pax` greens on
  `s.contains("checksum")` alone (a disjunction arm) -- a heal that
  verifies the checksum while leaving pax members refused-but-
  unparsed (the finding's second half) still flips the pin. The pax
  half is consulted by no literal in the pin.
- `defect_cmp_5_diagnostic_class_drift` reads `read_anchor(VALIDATOR)`
  only; the collection.rs short-frame arm the finding spans is
  consulted by no pin.

Both underlying defects healed REAL live; only the pin coverage is
thin -- exactly what F-AC-REV-3 records. The ledger row stays
`| fix lane pending | OPEN |` for corr-w25-acrev. Confirmed, not
re-minted.

## Union honesty

Line-set drop audit, both edges (P1->merge, lane->merge):

- TRACK-U-NATIVE-USERLAND.md: 0 drops both directions (the corr row
  inserted as the new END row; the prior END row survives).
- lib.rs: 0 drops both directions (END decl `pub mod
  r_corr_w25_component;` appended last at the merge).
- .gitignore: 0 drops both directions (the lane's four negations
  present: brace + two unbraced twins + sidecar).
- AUDIT_FINDINGS.md: P1->merge drops exactly the five
  `| F-CMP-* | ... | fix lane pending | OPEN |` rows; each id is
  present at the merge in its superseded form
  `| corr-w25-component | MERGED |`. Cell-wise diff on each row:
  only assignee + status cells move; every other cell byte-verbatim.
  lane->merge: 0 drops.
- kernel/src: P2->merge EMPTY (byte-intact heal reach).

No union-eat.

## Ledger

Canonical at merge and live:

- `| F-CMP-1..5 | n | ... | corr-w25-component | MERGED |` -- each
  row byte-identical between merge blob and live file.
- `| F-AC-REV-1..3 | n | ... | fix lane pending | OPEN |` --
  standing for the corr-w25-acrev corrective.
- Zero `### rev-corr-component findings` section and zero
  `| F-CC-REV-*` rows -- this review mints nothing.

## Sidecar consistency

`kernel/logs/solo-integration/corr-component.cmd.txt` names the lane
branch + fork `f69a382c6` and points at
`kernel/logs/corr-w25-component/` receipts. At the merge:
`suite-head.txt` / `suite-module.txt` (paired runs; the 4 ambient
failures are the disclosed census/lexical-spine recounts),
`defect-flips.txt` (5/5 red->ok), `cargo-check.txt`,
`abi-freeze.txt` (PASS, amendment-backed drift), `fmt.txt`. The
sidecar's own ambient-drift disclosure is accurate.

## Ambient disclosures at review tip (verified, NOT minted)

Census re-derived, never trusted:

```
cell              fork blob   corr head   merge      live(3f52ba61b)
TRACK-U `| ` rows   1_264       1_265       1_267      1_269
lib.rs `pub mod`    1_478       1_479       1_481      1_483
defect sites        1_637       1_637       1_653      1_664
kernel/src dir_loc  175_459     175_684     175_684    175_763
```

The corr pin's `live_census_cells` asserts its own head-time live
values (1_265/1_479/1_637/175_684 = fork + own admits) -- all real.
Its post-merge ambient red is the disclosed class its sidecar
itemizes; this lane's live fork recount (1_269/1_483/1_664/175_763)
is successor-admit drift only.

Site attribution, every occurrence accounted:

- fork->merge +16: `r_audit_virtio.rs` +7 defect fns (fused via
  #859) + `r_rev_corr_u31r1_records.rs` +9 (via #860);
  `r_corr_w25_component.rs` contributes 0 (assembled needles).
- merge->live +11: `r_rev_audit_component.rs` +10 (via #863) + one
  self-referential `fn defect_` mention inside a census re-aim
  comment in `r_audit_virtio.rs` (+1 via #862);
  `r_corr_w25_virtio.rs` contributes 0.

The corr pin's `live_census_cells` asserts its fork-time literals
(1_265/1_479/1_637); the post-merge ambient red is the disclosed
class its own sidecar itemizes. No finding.

## Minted findings (0n)

None. The corrective is sound on every checked surface; the only
residual (armed-pin under-coverage) is already minted as
F-AC-REV-3 and confirmed here without re-minting.

## Records produced by this lane

- Host pin `kernel/tests/r01a-host/src/r_rev_corr_component.rs`
  (21 tests; ZERO defect-site text -- census needle assembled).
- This document `docs/tracku/reviews/rev-corr-component.md`.
- TRACK-U `| rev-corr-component |` END row.
- lib.rs: sorted MODS seat (`r_rev_corr_cap_lifecycle_rev` <
  `r_rev_corr_component` < `r_rev_corr_io_irte`), pair-adjacent ROWS
  `| rev-corr-component |` directly after `| corr-w25-component |`,
  END decl `pub mod r_rev_corr_component;` + lane comment + Re-aim
  tag.
- `.gitignore` negations `!kernel/logs/rev-corr-component/**`
  (brace + two unbraced twins) +
  `!kernel/logs/solo-integration/rev-corr-component.cmd.txt`.
- Evidence `kernel/logs/rev-corr-component/` (merge-identity,
  heal re-derivations, union drops, census receipts, markers,
  gate tails) + sidecar
  `kernel/logs/solo-integration/rev-corr-component.cmd.txt`.

## Gates

```
cd /tmp && RUST_MIN_STACK=16777216 \
  R01A_HOST_REPO_ROOT=<wt> \
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml \
  --lib r_rev_corr_component          # see sidecar suite tail
bash tools/check-abi-freeze.sh        # verbatim tail in evidence
rustfmt --edition 2021 own pin only
marker scan + US-ASCII
```

Verbatim tails land in `kernel/logs/rev-corr-component/` and the
sidecar `kernel/logs/solo-integration/rev-corr-component.cmd.txt`.
PR base `wave1-integration`; the integrator merges.
