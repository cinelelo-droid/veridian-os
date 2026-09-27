# REVIEW-MTCORE-1 — adversarial review of the a-mtcore-corr corrective

Date: 2026-09-27. Branch `rev/mtcore-1` off `hoplite/parion-f1e092d0`
tip `516ccf44` (the corrective merge itself: `a-mtcore-corr` merge =
`306c79d6`, corrective commit `1f8eeac3` "a-mtcore-corr: ×10").
Review lane — findings filed, no code fixed (pin file + this report +
ledger row + sidecar only; zero kernel/src and zero crates/ source
bytes moved).

Under review: the a-mtcore-corr corrective's claim list
(`docs/corr/A-MTCORE-1-CORRECTIVE.md`) — 10/10 findings claimed FIXED
on `crates/microtensor-core` (the int4 weight-only tensor core, 18
files / 3,369 LoC post-merge): F-1 panic surface → typed refusals,
F-2 i64 saturating reference parity, F-3 single-regime lane fold,
F-4 detect-once `AtomicU64`+`FEATURES_VALID` cache, F-5
`DispatchPolicy::Deterministic` + `Auto` order-swap doc, F-6 real
`InvalidValue` refusal, F-7 `groups_per_row` ordering, F-8 honest
infallible `packed_len`, F-9 docs/manifest honesty + smoke self-test
typed failures, F-10 compat-label features + dead `extern crate`.

Audit under closure: `docs/audit-mtcore-1.md` (0c/0M/5m/5n).

Verdict: **REVISE** — `0c/0M/1m/5n` (0 critical / 0 major / 1 minor /
5 notes). Every claimed mechanism verified in merged truth — the
minor is a semantic overclaim in the F-2/F-3 closure cell: the
reference arm now saturates, but "parity" with `dpbusds` is falsifiable
whenever a single i32 lane saturates mid-stream while the row total
stays in range. The five notes are doc-precision and adjacent
panic-surface residue, none reaching production paths.

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|---------------------------|------------------|
| R-MTCORE-1-1 | **minor** | `crates/microtensor-core/src/quant/vnni.rs:137-152,159-165,178-189` vs `crates/microtensor-core/src/backends/avx512_vnni.rs:199-203,209` | **The F-2/F-3 "parity" cell overclaims: i64→i32 clamp models ONE saturating accumulator, but `dpbusds` saturates PER i32 lane — a mixed-sign lane stream diverges.** Constructed and executed the counterexample in the crate's own test harness (`/tmp/mtcore-test`, production fns called directly): 20,000×64B chunks with lane 0 summing +129,540/chunk and lane 8 −130,560/chunk — the reference (`i64` `saturating_add` + final `.clamp(i32::MIN..i32::MAX)`) returns the true total −20,400,000; per-lane `saturating_add` semantics fold MAX+MIN to **−1**. No wrap on either side — F-3's single-regime claim holds — but "parity holds at 70k-element rows" (`A-MTCORE-1-CORRECTIVE.md` F-2 cell) is falsifiable the moment any lane saturates while the total is in-range. Latent reach: the `avx512-vnni` feature is enabled nowhere in-tree and the door is behind `is_implemented() == false`, so no production path consumes the divergence; the 70k regression only exercises fold-level saturation (~4.4k products/lane ≈ 1.4e8 < i32::MAX). | Narrow the doc claim (row-total clamp, not lane parity) or accumulate each i32 lane in its own `saturating_add` arm in the reference — matching `_mm512_dpbusds_epi32`'s real semantics. |
| R-MTCORE-1-2 | note | `crates/microtensor-core/src/dispatch.rs:52-53` vs `:60-73` | **Comment census off by one**: "`PlatformFeatures` is nine `bool`s … bits 0..=8 hold the fields" — `pack_platform_features` writes **ten** bools into bits 0..=9 (`x86_avx512_os_support` at bit 9). The packing itself is correct; only the prose miscounts. | Fix the comment to ten bools / bits 0..=9. |
| R-MTCORE-1-3 | note | `crates/microtensor-core/src/smoke.rs:67,73` (+`:105` on `run_microtensor_core_smoke`) | **Production-code panic channels survive the F-1 sweep**: `test_grouped_scales` keeps `groups_per_row(k, group_size).unwrap()` and `assert_eq!(groups, 3)` in non-`#[cfg(test)]` code, and `run_microtensor_core_smoke`'s own caller path `.unwrap()`s at :105 inside the file's `main`-shaped entry. All on constant args (k=5, group_size=2 → provably never fires) — dead channels, not reachable-from-input; but the audit's "zero panic channel on production paths" cell is not literally true and these are the only `unwrap`/`assert` bytes left crate-wide. | Convert to typed refusal or `#[cfg(test)]` gate; or amend the claim to "public API surface". |
| R-MTCORE-1-4 | note | `crates/microtensor-core/src/features.rs:100-111` feeding `crates/microtensor-core/src/backends/avx512_vnni.rs:6-8` | **A second detector persists outside the cache, and the corrective's own text says otherwise.** The report's F-4 cell claims "the crate never used `is_x86_feature_detected!`" — literally false: `detect_host_features()` is five `std::arch::is_x86_feature_detected!` calls under `cfg(std,x86)`, feeding `runtime_x86_avx512_vnni_available()` (`avx512_vnni.rs:7`) which `dot_u8_i8_into_i32` consults at :103. `DispatchPolicy`-driven dispatch never reaches it (VNNI door is `is_implemented() == false`) and the std macro self-caches, so the detect-once cache's coverage claim is effectively true on all reachable paths — but a second detector exists and the doc denies it. | Reword the F-4 cell to "no dispatcher consumed it"; optionally route `runtime_x86_avx512_vnni_available` through `detect_runtime_platform_features` for a single detector. |
| R-MTCORE-1-5 | note | `docs/corr/A-MTCORE-1-CORRECTIVE.md:30` vs `crates/microtensor-core/src/kernels/scalar.rs:24,67,116,165` + `tiled.rs:75,165` + `backends/avx2.rs:168,219` | **F-8 site census miscounted twice**: the cell says "All five call sites (`scalar.rs` ×3, `tiled.rs` ×2, `avx2.rs` ×2)" — that parenthetical is already seven, and merged truth is **eight** (`scalar.rs` ×4: :24/:67/:116/:165). Substance verified — all eight call `packed_len(k)` bare, `checked_packed_len` is deleted crate-wide, no folded site lost a check — only the enumeration is wrong. | Fix the census: eight sites, `scalar.rs` ×4. |
| R-MTCORE-1-6 | note | `assist_engine/decode/src/stub.rs:61-64` (`pk`/`p_off`/`s_off` unchecked `*`/`+`) + `:175` slice index vs `:176` `.expect` | **The `.expect("dst is packed_len(k)")` is unreachable but a sibling panic leg is live**: `dst` is `packed[p_off + r*row_packed .. p_off+(r+1)*row_packed]` — structurally `packed_len(k)`, the claim's mechanism is sound. The panic surface sits one line earlier: `WeightPlan::for_config` checks only the *outer* products (`n_layers * per_layer` via `checked_mul`/`checked_add`) while the inner `pk = rows * packed_len(k)` and the `p_off`/`s_off` accumulations are unchecked `usize` arithmetic, and `ModelConfig::validate` bounds nothing — crafted dims (~2^33-scale `dim`) wrap `packed_bytes` small, then the slice index at :175 panics on the out-of-range range before the `.expect` ever runs. Pre-existing caller-side arithmetic, not a corrective regression — filed because the corrective asserted provability on this exact site. | Check the inner products in `WeightPlan::for_config` (`checked_mul` on `rows * packed_len(k)` + `checked_add` accumulators, mirroring the outer legs). |

## Axis dispositions

**Axis 1 — F-1 panic surface: VERIFIED.** Whole-crate grep for
`assert!`/`panic!`/`unwrap`/`expect` + input-derived indexing:
`quant/int4.rs` is clean — every public entry returns
`MicroTensorResult`; `encode_i4`/`set_i4` refuse out-of-range values
with `InvalidValue{name:"i4", min:-8, max:7}` (a real typed refusal,
the `debug_assert!` gone); `get_i4`/`set_i4` go through
`.get(index/2).ok_or(InvalidIndex)`/`get_mut` — never raw indexing;
`packed_len` is an infallible `pub const fn`. Drove every door with
adversarial inputs in `/tmp/mtcore-test` (production fns): empty
inputs, OOB indices, odd lengths, i8 min/max, `len % 32` edges 0..65 —
all typed refusals, zero panic. The only remaining panic bytes are
`smoke.rs`'s dead-channel constants (R-3) — not reachable from caller
input.

**Axis 2 — F-2/F-3 saturation: VERIFIED mechanism, REFUTED parity
(R-1).** `dot_u8_i8_reference` (:137-152), `sum_i8_reference`
(:159-165) and `dot_u8_i8_zero_point_corrected_reference` (:178-189)
all accumulate `i64` saturating + clamp `i32::MIN..i32::MAX` — the
wrap-regime differential the audit filed is gone (probed: 131,072-elem
all-positive row clamps at `i32::MAX`, `sum_i8` on 17M×−128 clamps at
`i32::MIN`). `avx512_vnni.rs` runs ONE regime: `_mm512_storeu_si512`
spill + `fold(0i32, saturating_add)` (:199-203) + saturating scalar
tail (:209); `_mm512_reduce_add_epi32` is absent crate-wide and the
lane fold is the mathematically identical `sum mod 2^32` — under no
wrap, per-lane sum == scalar sum, so the fold itself is exact. What
fails is the *parity* framing, not the fold (see R-1).

**Axis 3 — F-4 detect-once: VERIFIED.** `DETECTED_PLATFORM_FEATURES:
AtomicU64` + `FEATURES_VALID = 1<<63` (dispatch.rs:57-58): the probe
runs a raw CPUID+XGETBV, publishes via `store`/`Release`, later calls
read via `load`/`Acquire` — no torn read (64-bit atomic), no CAS
needed (racing first-callers compute the identical host result —
benign-once as documented). Every `DispatchPolicy`-reachable
dispatcher consumes the cache; the surviving second detector is
recorded as R-4.

**Axis 4 — F-5 Deterministic: VERIFIED.** The `Deterministic` arm maps
to `kernel::SCALAR_REFERENCE_INFO` (:119) — the sequential scalar
kernel with accumulation order fixed. The `Auto` doc (:9-17) honestly
describes the accumulation-order swap (parallel lanes, same values,
non-deterministic order) — verified against the arm's actual dispatch.

**Axis 5 — F-7 ordering: VERIFIED.** Both grouped doors call
`groups_per_row(...)?` FIRST — `quantize_row_symmetric_i4_grouped`
(int4.rs:186) and `dequantize_row_i4_grouped` (:253) — before every
buffer-length check; `groups_per_row` refuses `group_size == 0` with
`InvalidGroupSize{group_size}` (groups.rs). Probed: `group_size=0` on
short buffers returns `InvalidGroupSize`, never `InvalidLength` —
ordering holds under adversarial inputs.

**Axis 6 — F-8 `packed_len` honesty: VERIFIED substance, census
miscounted (R-5).** All eight call sites call `packed_len(k)` bare;
the signature is `pub const fn packed_len(values: usize) -> usize`;
`checked_packed_len` is deleted crate-wide; no folded site lost a
buffer check (each door still `checked_mul_len`-bounds its buffers).

**Axis 7 — F-9/F-10 docs/manifest: VERIFIED with adjacent surface
(R-6).** README/contract/manifest claims now match the real surface;
`stub.rs:176`'s `.expect` is structurally unreachable (its `dst` is
exactly `packed_len(k)` wide) — the live panic leg one line earlier
is filed as R-6. Feature labels are documented compatibility names
and `extern crate alloc` is gone.

**Axis 8 — pin honesty: VERIFIED.** `r_mtcore_corr.rs`'s 11 tests are
source-anchor pins (the farm's mechanism-pin convention; the suite has
no `microtensor-core` dep — functional evidence for this review lives
in `/tmp/mtcore-test`, 8 adversarial probes, all green).
`r_mtcore_audit1` IS declared in lib.rs (the orphan trap is not
sprung) and its 12 `a-mtcore-corr` re-aim markers in place at
equal-or-greater strength — spot-checked f1 (:292-330: four refusal
needles + two checked-access needles + contract anchor + panic
absence), f2 (:338-362: five i64/sat needles + wrap absence +
fallback anchor), f3 (:370-385: dpbusds + sat-fold + sat-tail +
reduce_add/`+=` forbidden). Standalone crate test replicated the
lane's `/tmp/mtcore-test` method: `cargo test` → **60 passed / 0
failed**.

## Re-aims

None applied to prior pin files. `successor_admits` MODS/ROWS sorted
inserts (`"r_mtcore_rev1"` after `"r_mtcore_corr"`; `"| mtcore-rev-1 |"`
between `"| mem-rev-1 |"` and `"| pci-r1-corr |"`) admit this lane's
END placements through the union, and every prior reader that can see
the true ledger END already ends its last-row assert with the
`|| crate::successor_admits(...)` escape hatch — the suite confirms.
Two structural traps handled without file edits: (a) files whose
`.split("## U-ledger").nth(1)` view truncates at the ledger's own
prose mentions cannot see END rows by construction and needed nothing;
(b) `rfind("## U-ledger")`-style readers lose their END view when the
latest row's own text contains the heading, so this lane's ledger row
omits the literal `## ` prefix in its prose.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel`
- standalone crate test: `cp -r crates/microtensor-core
  /tmp/mtcore-test && cd /tmp/mtcore-test && cargo test`

Results and the commit SHA are recorded in the sidecar
`kernel/logs/solo-integration/mtcore_rev_1.cmd.txt`.
