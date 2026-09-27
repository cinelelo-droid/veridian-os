# A-MTCORE-1 Corrective — audit-mtcore-1 findings

**Verdict: `findings-closed`** — all ten findings FIXED.

Lane: `a/mtcore-corr` · branch `a/mtcore-corr` · cut from
`hoplite/parion-f1e092d0` tip `1704cfae` (the merge carrying
`docs/audit-mtcore-1.md`, verdict `findings-filed` 0c/0M/5m/5n).
Anchors re-derived at that tip — the audit's own anchors were cut at
`8da2f1eb`; line numbers below are post-merge shapes.

Convention: one commit `a-mtcore-corr: ×N`; crate-internal fixes only —
`shared/` wire alphabet byte-identical (`tools/check-abi-freeze.sh`
PASS); the audit's finding pins in `r_mtcore_audit1.rs` re-aimed IN
PLACE at equal-or-greater strength onto the fixed shapes (each carries
an `a-mtcore-corr` marker), plus a new closure pin module
`kernel/tests/r01a-host/src/r_mtcore_corr.rs` declared at lib.rs END.
TCG-only evidence; nothing here claims hardware.

## Dispositions

| finding | verdict | pre-fix anchor (audited tree) | post-fix anchor (this lane) | what landed |
| --- | --- | --- | --- | --- |
| F-MTCORE-1-1 | **FIXED** | `quant/int4.rs` `assert!`s + raw `packed[i]` indexing | `int4.rs` `InvalidLength`/`InvalidIndex`/`InvalidValue` refusals; `get`/`get_mut` + `ok_or` | Every pub fn (`encode_i4`, `get_i4`, `set_i4`, `quantize_row_symmetric_i4`, `dequantize_row_i4`, `*_grouped`) returns `MicroTensorResult`; three new typed variants in `error.rs` (`InvalidIndex{name,index,extent}`, `InvalidValue{name,value,min,max}`, `SelfTest{name}`); zero `assert!`/raw indexing on the production input path. Scalar/tiled kernels propagate `get_i4(...)?.` |
| F-MTCORE-1-2 | **FIXED** | `quant/vnni.rs` `sum +=` i32 accumulators | per-lane `i32` `saturating_add` quads + saturating lane fold (`dpbusds_lane_fold`) | `dot_u8_i8_reference`, `sum_i8_reference`, and the `zero_point_corrected` correction leg run the real `dpbusds` regime — sixteen `i32` lanes, one saturating add of the exact four-product quad per 64-byte chunk, saturating fold, saturating tail — **bit-for-bit** `_mm512_dpbusds_epi32` parity. Amended (mtcore-r1-corr): the i64 single-accumulator + clamp regime this cell first described was falsified by REVIEW-MTCORE-1 R-1 (per-lane −1 vs single-accumulator −20,400,000 on a mixed-sign lane stream) — the per-lane machine is the honest closure. |
| F-MTCORE-1-3 | **FIXED** | `backends/avx512_vnni.rs` `_mm512_reduce_add_epi32(acc)` + `result +=` tail | `_mm512_storeu_si512` lane spill + `saturating_add` fold; `result.saturating_add(...)` tail | One accumulation regime end-to-end: dpbusds saturating lanes → saturating horizontal fold → saturating scalar tail. `_mm512_reduce_add_epi32` removed (it wrapped lanes the main loop had saturated). |
| F-MTCORE-1-4 | **FIXED** | `dispatch.rs` per-call `detect_x86_runtime_features()` (raw CPUID+XGETBV) | `static DETECTED_PLATFORM_FEATURES: AtomicU64` + `FEATURES_VALID` bit; benign-once publish via Acquire/Release | Each process probes CPUID at most once; the auto-dispatch doors read the atomic cache. Contract §9.3/§9.1 reworded to the real mechanism (the crate never used `is_x86_feature_detected!`; the kernel proxy remains a documented future prerequisite for `avx2` enablement and plugs into this same cache seam). Amended (mtcore-r1-corr): REVIEW-MTCORE-1 R-4 found a residual `detect_host_features()` std-macro detector in `features.rs` feeding the VNNI runtime gate — deleted; `runtime_x86_avx512_vnni_available()` now reads the same cache, so the "never used" clause is literal. |
| F-MTCORE-1-5 | **FIXED** | `DispatchPolicy::Auto` silently swaps FP accumulation order | enum doc "Determinism note" + new `DispatchPolicy::Deterministic` + README determinism section | `Auto` documents that AVX2 lane-parallel vs scalar sequential is not bit-exact; `Deterministic` maps unconditionally to `SCALAR_REFERENCE_INFO` for identical bits on every host (README + PORT_MANIFEST updated). |
| F-MTCORE-1-6 | **FIXED** | `debug_assert!((INT4_MIN..=INT4_MAX).contains(&value))` ×2 | `encode_i4` → `MicroTensorResult<u8>` refusing `InvalidValue{name:"i4",value,min:-8,max:7}` | The range gate is a real typed refusal in all build profiles; `set_i4` forwards it via `?`. Zero `debug_assert!` remains in production code. |
| F-MTCORE-1-7 | **FIXED** | grouped doors `assert!`d buffer lengths before `groups_per_row` | `let groups = groups_per_row(..)?` runs FIRST in both grouped doors | `group_size == 0` refuses `InvalidGroupSize` before any length is consulted; `packed`/`scales`/`out` miscounts are `InvalidLength`. No `assert!` in either body. |
| F-MTCORE-1-8 | **FIXED** | `checked_packed_len` infallible + 8 dead `?`/`.unwrap()` sites | `pub const fn packed_len(values: usize) -> usize` (honest doc); callers use it bare | All eight call sites (`scalar.rs` ×4, `tiled.rs` ×2, `avx2.rs` ×2 — folded into the unchecked fns' Result return) call `packed_len(k)`; the `checked_` name is deleted crate-wide. Amended (mtcore-r1-corr): REVIEW-MTCORE-1 R-5 corrected this cell's census — it said five sites (`scalar.rs` ×3); the truth is eight (`scalar.rs` ×4). |
| F-MTCORE-1-9 | **FIXED** | README phantom exports `TensorView`/`matmul_f32`/…; manifest "Auto prefers AVX-512 VNNI" | README rewritten to the real re-exports + `microtensor_core::dispatch::`/`api::` paths; manifest states Auto NEVER selects AVX-512 VNNI | `FutureX86Avx512VnniInt4` is ReservedFuture and unreachable via any `DispatchPolicy`; docs now say so. smoke.rs self-test failures carry `MicroTensorError::SelfTest` instead of the `UnsupportedKernel` mislabel. |
| F-MTCORE-1-10 | **FIXED** | `portable`/`int4`/`cache-tiling` gate nothing; dead `extern crate alloc` | Cargo.toml comment block documents all four as compatibility labels; `extern crate alloc` removed | Consumers' feature lists (`assist_engine/decode`, `llm_agent` declare `["portable","int4","cache-tiling"]`) keep resolving; the label semantics are now documented in Cargo.toml, README feature table, and PORT_MANIFEST. |

## Residuals / carries

- None carried. All ten findings FIXED. Known-good structural
  constraints verified while fixing: the contract §2 "unbreakable"
  claim now holds literally; `assist_engine/decode/src/stub.rs` is the
  only non-crate caller of `quantize_row_symmetric_i4`. Amended
  (mtcore-r1-corr): REVIEW-MTCORE-1 R-6 found `stub.rs`'s
  `WeightPlan::for_config` checked only the outer products — the
  `pk`/`p_off`/`s_off` inner arithmetic could overflow a crafted config
  and the `dst` slice index at old :175 was a live panic leg. Every
  inner product/sum is now `checked_*` into `WeightArenaTooSmall`, and
  the closure is a `Result`-returning `get_mut` door — the `.expect`
  and the index panic are both gone.

## Caller impact

- `assist_engine/decode/src/stub.rs` :176 — `quantize_row_symmetric_i4`
  now returns `MicroTensorResult<f32>`; the single call site gained
  `.expect("dst is packed_len(k)")` at the time (the closure `dst` IS
  exactly `packed_len(k)` — structurally proven, so the expect could
  never fire). Amended (mtcore-r1-corr): R-6 replaced the expect and
  its sibling slice-index panic leg with a `Result`-returning closure
  (`get_mut` + `?`), and `for_config` now `checked_*`-verifies every
  inner product — the site is a typed `WeightArenaTooSmall` refusal.
- `llm_agent/src/microtensor_core_smoke.rs` — `run_microtensor_core_smoke()`
  signature unchanged (`MicroTensorResult<()>`); smoke failure kind is
  now `SelfTest` instead of `UnsupportedKernel`.

## Mechanical recount — `crates/microtensor-core` at this lane's tree

| measure | audited (`8da2f1eb`) | after |
| --- | ---: | ---: |
| `.rs` files | 18 | 18 |
| LoC | 2,953 | **3,369** (+416) |

Delta: `int4.rs` +211 (typed refusals + 9 new regression tests),
`dispatch.rs` +110 (AtomicU64 detection cache + Deterministic variant +
3 regression tests), `error.rs` +32 (InvalidIndex/InvalidValue/SelfTest
+ Display arms), `vnni.rs` +58 (i64 saturating accumulators + 4
long-row parity tests), `avx512_vnni.rs` +7 (saturating lane fold +
tail), `avx2.rs` +1, `lib.rs` −3 (dead `extern crate alloc`).

## Gates (verbatim transcripts in `kernel/logs/solo-integration/a-mtcore-corr.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib` — host pin suite; counts in the U-ledger row.
- `bash tools/check-abi-freeze.sh` — PASS (no `shared/` bytes touched).
- `cargo check -p veridian-kernel` — clean.
- Crate suite: `cargo test` run standalone at `/tmp/mtcore-test` (the
  workspace's `-Zbuild-std` config collides with the test-harness
  sysroot `core` — E0152, a known workspace quirk; the crate has no
  path deps so a byte-identical copy exercises the identical sources) —
  **60 passed; 0 failed** (was 44 pre-lane: +16 regression cases —
  typed-refusal, long-row saturation, ordering-before-index, cached
  detect idempotent). `cargo check --features avx2` / `avx512-vnni` /
  `--no-default-features` / `std` all clean.

## Pins

- `r_mtcore_audit1.rs` — all ten finding pins re-aimed in place onto
  the fixed shapes (12 `a-mtcore-corr` markers); census re-derived
  (18 files, 3,369 LoC).
- `r_mtcore_corr.rs` (new, lib.rs END) — per-finding closure pins +
  own artifacts: report exists with all 10 dispositions, sidecar
  exists, `| a-mtcore-corr |` at `## U-ledger` END,
  `pub mod r_mtcore_corr;` at lib.rs END, successor_admits coverage,
  caller-shape census (stub.rs 455 LoC).
