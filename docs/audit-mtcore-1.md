# audit-mtcore-1 — the 34th external audit cycle (microtensor-core numeric spine)

**Engagement:** lane `audit/mtcore-1`, the 34th external adversarial
audit cycle for VeridianOS — the **first-ever dedicated cycle on
`crates/microtensor-core`** (2,953 LoC / 18 files — the tensor engine
under the assistant's model path: int4 weight-only matmul primitives —
scalar reference + portable cache-tiled + feature-gated AVX2/AVX-512
backends — the nibble quantize/dequantize family, the dispatcher/policy
layer, and the runtime feature detection feeding the GGUF runtime).
The eighth cycle (audit-llm-1) audited the *consumers* — llm_agent's
own local `microtensor.rs`, the decode stub, the toolcall surface —
but this crate, the shared numeric layer they were ported *from*, had
never had its own pass. The crate's own contract
(`VERIDIANOS_INTEGRATION_CONTRACT.md`) declares §2 `quant::int4::*` +
`kernels::scalar::*` + `kernels::tiled::*` the "unbreakable" Ring-3
surface and §9.3 mandates a kernel feature proxy — *"never executes
raw CPUID in Ring 3"* — so the audit pits those claims against the
code that actually runs.

**Audited tree:** integration branch `hoplite/parion-f1e092d0`, HEAD
`8da2f1eb`. Branch `audit/mtcore-1`. All file:line cites are at
`8da2f1eb`, re-derived by content search — the pin file
(`kernel/tests/r01a-host/src/r_mtcore_audit1.rs`) re-derives each
load-bearing anchor at whatever HEAD it runs on.

**Adversary:** a caller inside the designed caller set — a Ring-3
agent process feeding the crate model-derived dims/offsets (the
decode stub's `matvec`/`fabricate` legs are the only in-tree
production callers; the GGUF reader does **not** route here), plus
the API-level adversary on the internal surface (crafted
`(m,n,k,group_size)` tuples, short/mismatched buffers, forged
`PlatformFeatures`, degenerate `TileShape`s, extreme `f32` rows —
NaN/Inf/subnormal — and `i4` values outside `[-8,7]`). Boundary:
caller-provided output buffers (`c`, `packed`, `scales`, `out`) —
any write outside the validated extent, any read outside the input
extent, and any panic where the contract promises a typed refusal.

**Method:** adversarial+fidelity, read-only on source (the lane
authors report + host pins + ledger row + sidecar only). All 18
files' production code walked end-to-end; class sweep
(`unwrap`/`expect`/`panic!`/`assert!`, `as` truncations,
`wrapping_`/`saturating_`/`checked_` asymmetries, `unsafe` blocks and
their asserted invariants, `unsafe impl`-adjacent `#[target_feature]`
gates, divide sites on caller-controlled divisors) run crate-wide
after the per-file pass; caller census (who passes the dims) run
tree-wide.

**Verdict: `findings-filed`** — 0 critical, 0 major, **5 minor**,
**5 notes**. The record moves to
`audit: cycle delivered — findings-filed (0c/0M/5m/5n)`.

The crate's core loop is honest: every matmul door runs an
exact-length validator over `checked_mul_len` products before a
single store, every index expression is provably in-extent
post-validation, the AVX2 backend re-gates the runtime feature check
inside its `*_after_validation` body so a forged `PlatformFeatures`
cannot reach `#[target_feature]` code, and the XGETBV/CPUID sequence
follows the Intel legality spec (leaf-7 gated on max leaf, XGETBV
gated on OSXSAVE). What remains is a panic-on-input API surface on
the contract-sanctioned quantize family, a VNNI emulation layer whose
scalar accumulators do not implement the saturation semantics they
claim to mirror, a per-call raw-CPUID dispatch path contradicting the
contract's proxy mandate, and documentation drift (a README API
block naming types that do not exist; a manifest claiming the Auto
dispatch prefers AVX-512 VNNI — it never can).

## A. Surfaces table

| surface | anchors (file:line) | verdict |
|---|---|---|
| `lib.rs` — module decls + re-exports :1-25 | re-exports the real surface only | **CONFORMANT** |
| `error.rs` — `MicroTensorError` alphabet + `checked_mul_len` :29-57 | `rows.checked_mul(cols)` — only fallible-arith helper in crate | **CONFORMANT** — closed, total alphabet; the one overflow-checking primitive is sound |
| `api.rs` — `BackendKind`/`KernelKind` enums :3-60 | `FutureX86Avx512Vnni` honest placeholder kinds | **CONFORMANT** |
| `features.rs` — `PlatformFeatures` flags + std `detect_host_features` :80-120 | `is_x86_feature_detected!` incl. OS gating; no_std → `scalar_only` | **findings-filed** (F-MTCORE-1-4 — second, divergent detector) |
| `kernel.rs` — `KernelInfo` table :60-140 | `is_dispatchable = is_implemented && feature` — AVX512 `is_implemented=false` | **CONFORMANT** — metadata honest: the 512 kernel can never dispatch |
| `dispatch.rs` — `DispatchPolicy`, `select_kernel` :32-60, `matmul_*_dispatch_into` / `*_auto_into` :63-170 | Auto → AVX2-if-dispatchable else portable-tiled; auto calls `detect_runtime_platform_features()` per call | **findings-filed** (F-MTCORE-1-4 per-call CPUID + contract §9.3; F-MTCORE-1-5 silent semantic switch; F-MTCORE-1-9 manifest drift) |
| `kernels/scalar.rs` — `matmul_f32_i4_rows_*_into` + validators :17-60 | every extent exact-`==` vs `checked_mul_len` products; all indexing provably in-bounds | **CONFORMANT** — verified: no OOB, no partial-write, `k==0` zeroes `c` fully |
| `kernels/tiled.rs` — `TileShape` + `matmul_*_tiled_*_into` :15-95 | tile bounds `min(start+tile, dim)` — start+tile overflow proved impossible | **CONFORMANT** — verified (loop-advance invariant keeps `start+tile < 2^62`) |
| `quant/int4.rs` — `packed_len`/`checked_packed_len`, `encode/decode/get/set_i4` :9-55, `quantize_*`/`dequantize_*` :79-200 | `assert!` + raw `packed[i]` indexing as the length-refusal channel | **findings-filed** (F-MTCORE-1-1 panic surface on the contract's "unbreakable" list, F-MTCORE-1-6 debug-only range gate, F-MTCORE-1-7 check ordering, F-MTCORE-1-8 infallible `checked_`) |
| `quant/groups.rs` — `groups_per_row` :8-16 | `group_size==0` → typed `InvalidGroupSize` before any division | **CONFORMANT** — verified fail-closed |
| `quant/vnni.rs` — `expand_i4_row_to_i8`, `quantize_f32_row_to_u8_asymmetric`, `dot_u8_i8_*_reference`, `sum_i8_reference` :50-185 | non-saturating `i32` accumulator claiming `_mm512_dpbusds_epi32` parity | **findings-filed** (F-MTCORE-1-2) |
| `backends/x86.rs` — `detect_x86_runtime_features_x86` :110-160 | raw `__cpuid_count` + `_xgetbv`, uncached | **findings-filed** (F-MTCORE-1-4) — the CPUID/XGETBV *sequence itself* is correct: leaf7 gated on max_leaf, XGETBV gated on `xsave && osxsave`, XCR0 masks match spec |
| `backends/avx2.rs` — pub fns → `*_after_validation` → `*_unchecked` :60-230 | runtime re-gate inside every entry; all lanes via scalar `set_ps` gathers + one `storeu` to a stack array | **findings-filed** (F-MTCORE-1-8's `.unwrap()` sites) — **verified**: forged features cannot reach `#[target_feature]` code |
| `backends/avx512_vnni.rs` — stub matmuls → scalar; `dot_u8_i8_vnni_*` :60-205 | saturating main loop + wrapping reduce + non-saturating tail | **findings-filed** (F-MTCORE-1-3) — feature never compiled in-tree |
| `smoke.rs` — `run_microtensor_core_smoke` :20-105 | self-test misuses `UnsupportedKernel` for math mismatches | **findings-filed** (nit — folded into F-MTCORE-1-9 doc/label drift) |
| `Cargo.toml`/`README.md`/`PORT_MANIFEST.txt`/`VERIDIANOS_INTEGRATION_CONTRACT.md` — crate docs | feature table vs. cfg-gate census; API block vs. lib.rs exports | **findings-filed** (F-MTCORE-1-9 phantom API + false 512 preference, F-MTCORE-1-10 decorative features) |

## B. Findings

### F-MTCORE-1-1 (minor) — the contract's "unbreakable" `quant::int4::*` surface panics on caller miscounts: `assert!` and raw indexing where the matmul door returns typed `MicroTensorError`

The integration contract §2 names `quant::int4::*` one of the four
APIs "the VeridianOS Ring 3 host may assume are unbreakable." The
matmul family implements that promise as typed failures —
`validate_matmul_f32_i4_rows` returns `MicroTensorError::InvalidLength`
for every extent violation. The quantize/dequantize family instead
runs bare `assert!`s and unchecked index expressions:

```rust
// int4.rs:81 — inside `quantize_row_symmetric_i4`, returns f32 (no Result):
assert!(
    packed.len() >= required,
    "packed output too small for INT4 row"
);
// int4.rs:113-117 — `dequantize_row_i4`:
assert!(out.len() >= k, "dequantized output row too small");
assert!(packed.len() >= packed_len(k), "packed input too small for INT4 row");
// int4.rs:35,50 — the leaf accessors index with no check at all:
let byte = packed[index / 2];          // get_i4
let byte = &mut packed[byte_index];    // set_i4
```

`quantize_row_symmetric_i4_grouped`/`dequantize_row_i4_grouped` carry a
`MicroTensorResult` signature yet still `assert!` on `packed`, `out`,
and `scales` lengths (int4.rs:131-139, 186-195) — the signature
promises a refusal channel the implementation doesn't use.

Reach bound: any caller that miscounts `packed_len(k)`/`groups_per_row`
— or hands a stale-buffer/`k` pair — panics the calling domain instead
of receiving `Err`. In no_std Ring-3 a panic is an abort of the agent,
so the seam converts a recoverable caller bug into domain death.
Verified *not* reachable with a live OOB or stale-write: every assert
fires *before* the first store (`take(required)` zeroing follows the
assert), and the in-tree caller (`stub.rs::fabricate`) sizes its arena
from the same `packed_len` — the hole is the *channel*, not the bounds.
Fix sketch: route every `assert!` through `MicroTensorError` (the
grouped variants already return `Result`; `quantize_row_symmetric_i4`
needs a `Result`-typed sibling or a `_try` variant), and keep `get_i4`/
`set_i4` private or add `_checked` forms.

### F-MTCORE-1-2 (minor) — VNNI reference dots accumulate in non-saturating `i32`: the claimed `_mm512_dpbusds_epi32` parity fails on long rows, and the fallback is the default-build's only arm

`quant/vnni.rs:126` documents `dot_u8_i8_reference` as emulating
"the raw accumulation of `_mm512_dpbusds_epi32`" — the hardware
saturates each lane at `i32`. The code accumulates a plain `i32`:

```rust
// vnni.rs:142
sum += (x_val as i32) * (w_val as i32);
// vnni.rs:154  (sum_i8_reference)
sum += v as i32;
// vnni.rs:178  (zero_point_corrected)
Ok(raw_dot - correction)
```

Worst case per addend is `255 * 128 = 32,640`, so the accumulator
overflows once `len > i32::MAX / 32,640 ≈ 65,856` — wrapping in release,
panicking in debug. `sum_i8_reference` wraps past `~16.7M` elements;
the `-correction` subtract re-opens the hole even when `raw_dot` is
small. Hardware VNNI *saturates per lane*, so on the divergent range
the reference disagrees with the instruction it documents — and the
disagreement is silent wrong-bits, not an error.

Reach bound: `dot_u8_i8_vnni_into_i32` (the only in-tree path to this
reference, avx512_vnni.rs:200-ish) reaches it whenever runtime
detection finds VNNI **and** the `avx512-vnni` cargo feature is off —
which is every in-tree build, since nothing enables that feature. No
in-tree caller passes a len > 65k, so today it is latent — but the
function is `pub`, the crate is the tensor layer for a model path, and
row lengths are model-derived: the trigger is an ordinary large
`n`/`k`, not an edge case. Fix sketch: accumulate in `i64` (or
`saturating_add`/`i64` intermediate then `clamp` to `i32`) to match
the documented saturation; document the row bound if a plain `i32`
accumulator is intentional.

### F-MTCORE-1-3 (minor) — `dot_u8_i8_vnni_unchecked` mixes saturation regimes: saturating main loop, wrapping horizontal reduce, non-saturating scalar tail

The feature-gated SIMD impl (avx512_vnni.rs:167-205) runs
`_mm512_dpbusds_epi32` (saturating per lane) on 64-byte chunks, folds
the 16 lanes with `_mm512_reduce_add_epi32` (**wrapping** lane sum —
two saturated `i32::MAX` lanes already wrap), then finishes the tail
with:

```rust
// avx512_vnni.rs:202
result += (x_u8[i] as i32) * (w_i8[i] as i32);
```

— a plain non-saturating add onto the folded value. Three regimes in
one function: lane-saturating, fold-wrapping, tail-wrapping. A
length that saturates a lane mid-chunk then accumulates a large tail
produces a value no pure-saturating implementation would emit.

Reach bound: latent — the function exists only under
`#[cfg(feature = "avx512-vnni")]`, which nothing in-tree enables, and
the contract marks the backend silenced. Filed for the corrective
lane: when the feature is ever enabled, tail lanes need the same
saturating discipline (or an `i64` acc) as the vector loop, and the
`_mm512_reduce_add_epi32` fold needs the caveat documented.

### F-MTCORE-1-4 (minor) — `detect_runtime_platform_features` runs raw `__cpuid_count`/`_xgetbv` on every auto-dispatch call; contract §9.3 mandates a kernel proxy and describes the wrong mechanism

Every `matmul_f32_i4_rows_auto_into` / `*_grouped_scales_auto_into`
call (dispatch.rs:76,132) runs `detect_runtime_platform_features()`
→ `backends::x86::detect_x86_runtime_features().to_platform_features()`
→ `__cpuid_count(0)`, `__cpuid_count(1)`, `_xgetbv(0)`,
`__cpuid_count(7)` — uncached, per call, on the per-matvec hot path.
The AVX2 `*_after_validation` bodies re-run the same sequence via
`runtime_x86_avx2_fma_available()` (avx2.rs:75,114) — second full
CPUID+XGETBV per call.

Contract §9.3 states the dispatcher "currently uses
`std::arch::is_x86_feature_detected!`" and "MUST be replaced with a
kernel-provided feature proxy … Never executes raw CPUID in Ring 3."
The code never used `is_x86_feature_detected!` on this path — that
macro only backs `features::detect_host_features()` (std-only, the
AVX-512 stub's gate) — so the contract describes a mechanism the code
doesn't run *and* records a proxy requirement the dispatch path
doesn't satisfy. Two divergent detectors now exist: raw CPUID for the
dispatch+AVX2 arms, std-macro for the VNNI arm.

Reach bound: today the callers are in-process tests/tools so this is
a conformance + throughput gap, not a reachable exploit — but §9.3's
point is that raw CPUID in Ring 3 sees *host* silicon, not the
feature set the loader chose to expose; a confined domain could
observe (and Auto-dispatch on) hardware the platform intended to
hide. Fix sketch: cache detection once per domain (thread/domain
creation), feed it from the kernel proxy the contract prescribes.

### F-MTCORE-1-5 (minor) — `DispatchPolicy::Auto` silently swaps FP accumulation semantics: AVX2 lane-parallel vs scalar sequential — identical inputs, host-dependent bits

The scalar kernel accumulates sequentially (`acc += x_row[col] * w`,
one ordering, deterministic). The AVX2 kernel accumulates eight lane
partials via `_mm256_fmadd_ps` then folds with `horizontal_sum_f32x8`
— a different association order, hence different rounding. Because
`Auto` selects AVX2 whenever the *host* advertises it, the same
`(m,n,k,x,w)` produces bit-different `c` on different machines (and on
the same machine depending on the `avx2` cargo feature) — while the
contract and crate docs market the scalar path as the "absolute
deterministic reference" and ship `Auto` as the default-feeling
policy (`matmul_*_auto_into`).

Reach bound: any consumer asserting bit-stability across hosts
(replay/verification, the smoke-harness parity claim in the crate
docs) gets silent divergence; not a memory hazard. Fix sketch:
document the non-associativity on `DispatchPolicy::Auto`, or make
`Auto` prefer the portable-tiled kernel and gate AVX2 behind an
explicit opt-in policy name.

### F-MTCORE-1-6 (nit) — `encode_i4`/`set_i4` range-check is `debug_assert!` only: release silently nibble-masks out-of-range values

```rust
// int4.rs:19,46
debug_assert!((INT4_MIN..=INT4_MAX).contains(&value));
// int4.rs:21-24 — the encoder then truncates:
(value as u8) & 0x0f
```

`200_i8` → `(200 as u8) & 0x0f = 8` → decodes as `-8`; `-9` → `7`.
In release builds the bad value is silently laundered into a legal
nibble instead of refused — the only witness is the debug build.
Fix sketch: promote to `assert!` (the function is cold-ish — packing,
not per-dot) or return `Result`, matching the error convention of the
rest of the crate.

### F-MTCORE-1-7 (nit) — grouped quantize/dequantize run `assert!` length-panics *before* the typed `groups_per_row` refusal: `group_size==0` + short buffer panics instead of `InvalidGroupSize`

```rust
// int4.rs:131-139 — quantized direction
let required = packed_len(row.len());
assert!(packed.len() >= required, "packed output too small for INT4 row");
let groups = groups_per_row(row.len(), group_size)?;   // typed Err — second
assert!(scales.len() >= groups, ...);
```

`dequantize_row_i4_grouped` (int4.rs:186-195) repeats the pattern —
`assert!(out.len() >= k)` and `assert!(packed.len() >= packed_len(k))`
both precede `groups_per_row(k, group_size)?`. A call with an
over-short buffer *and* `group_size == 0` panics at the assert instead
of returning the typed `InvalidGroupSize` — the panic channel shadows
the typed channel depending on which input is bad. Fix sketch: run
`groups_per_row` first (it's the only `?` in the function), or convert
all of them consistently with F-MTCORE-1-1.

### F-MTCORE-1-8 (nit) — `checked_packed_len` is infallible: the `checked_` name overclaims a failure mode that cannot occur, leaving dead `?`/`.unwrap()` at five call sites

```rust
// int4.rs:13
pub fn checked_packed_len(values: usize) -> MicroTensorResult<usize> {
    Ok(packed_len(values))   // packed_len = (v/2)+(v%2) — cannot overflow
}
```

`packed_len` can never fail — `(usize::MAX/2)+1` fits. The wrapper
exists only to keep the `?` shape at call sites; meanwhile
`avx2.rs:169` and `avx2.rs:219` `.unwrap()` it (dead unwraps that read
as real failure points to an auditor). Fix sketch: use `packed_len`
directly at sites that already validated `k`, or keep the name honest
(`packed_len_result`); drop the unwraps.

### F-MTCORE-1-9 (nit) — doc drift: README exports a phantom API surface; PORT_MANIFEST claims Auto prefers AVX-512 VNNI — the Auto arm can never reach it

README.md:52-53 advertises
`TensorView, TensorMut, QuantizedInt4, BackendPreference, MatmulBackend,
matmul_f32, matmul_int4` — **none exist in `lib.rs`'s exports** (the
real surface is `matmul_f32_i4_rows_*` + `DispatchPolicy` +
`PlatformFeatures` + the quant modules). PORT_MANIFEST.txt:36 claims
"**Auto dispatch** prefers AVX-512 VNNI if: feature enabled + x86_64 +
CPUID …" — `select_kernel`'s Auto arm (dispatch.rs:37-43) has no 512
arm at all, and `KernelKind::FutureX86Avx512VnniInt4.is_implemented()`
is hard `false`, so `is_dispatchable` can never select it — the
documented preference order is unexecutable. (`smoke.rs` also misuses
`MicroTensorError::UnsupportedKernel` to report self-test math
mismatches.) Fix sketch: re-write the README API block from `lib.rs`,
correct the manifest's dispatch-order paragraph, and give the smoke a
non-`UnsupportedKernel` failure label.

### F-MTCORE-1-10 (nit) — `portable`/`int4`/`cache-tiling` features gate nothing; `alloc` extern is unused — the feature table is decorative

Cargo.toml declares `default = ["portable", "int4", "cache-tiling"]`
plus `alloc` — but `grep '#\[cfg(feature' src/` finds gates only on
`std`, `alloc` (an unused `extern crate alloc;`), `avx2`, and
`avx512-vnni`. **No module, function, or line is gated by `portable`,
`int4`, or `cache-tiling`.** `--no-default-features` keeps the entire
quant+kernel API — the "modular" features in the manifest are labels,
not gates. `alloc` enables an `extern crate alloc;` that no source
file references (only `error.rs`'s std-gated `ToString` impl uses an
`alloc::` path — under `feature = "std"`, not `alloc`). Fix sketch:
either gate the modules (the contract §6.6 already expects
`--no-default-features` to shrink the surface — it only removes
`std`), or drop the dead feature names.

## C. Class cross-check

| hunting axis | result |
|---|---|
| unchecked indexing arithmetic (shape×stride) | **clean** — every matmul index (`row_m*k+col`, `row_n*packed_k`, `row_m*n+row_n`, `row_n*groups`) is bounded by exact-length validators over `checked_mul_len` products; verified by walking each index expression against its validator |
| wrap/overflow in dim products, `as` truncations | `checked_mul_len` on all extent products; `packed_len` can't overflow (`(v/2)+(v%2)`); tile-bound `start+tile` overflow proved unreachable (see §D); **`as` casts in vnni quantize collapse NaN deterministically to 0** — documented behavior, not a hole |
| uninit/partially-written buffer on early return | **clean** — all validators precede all writes; `k==0` arms zero the full `c`; `quantize` zeroes `required` bytes *before* the `max_abs==0` early return |
| alias violations | **clean** — `&mut`/`&` slice exclusivity makes alias input↔output impossible at the API type level |
| panic-on-input reachable from model bytes | **F-MTCORE-1-1** — the panic channel exists on the quant surface; in-tree reach is nil today (the GGUF path does not call this crate; `stub.rs` sizes from `packed_len` consistently), so filed as a contract violation, not a live trigger |
| division by zero on degenerate shapes | **clean** — `groups_per_row` refuses `group_size==0` with a typed `Err` before any `/`; `x.len() as f32` divide sites use caller-safe constants |
| NaN/Inf handling claims | **mostly honest** — IEEE propagation through matmul; `quantize_f32_row_to_u8_asymmetric` NaN→0 deterministic; `quantize_row_symmetric_i4` subnormal `max_abs` can return `scale=0.0` on a nonzero row (noted under F-MTCORE-1-6's release-mode silence family) |
| memory bound claims vs allocation | **clean** — zero allocation anywhere (`alloc` feature's extern is dead code — F-MTCORE-1-10); contract §4.2's "no dynamic allocation" holds |
| SIMD/unsafe invariants not asserted | **clean on gating, divergent on semantics** — every `#[target_feature]` body is reached only behind `runtime_x86_avx2_fma_available()`/`detect_*_features` re-gates (forged `PlatformFeatures` can't reach them — verified); the semantics claims are where the drift lives (F-MTCORE-1-2/-3 saturation fidelity) |
| assistant/KV-cache seam handing untrusted dims | **verified bounded today** — `stub.rs::matvec` slices arena ranges computed from `cfg` via `packed_len` then calls the dispatch door which re-validates exact lengths; GGUF `gguf_model.rs` uses its own dequant+dot and never enters this crate; `microtensor-kv-cache` does not call it. The crate's exposure to model-derived dims is currently zero — the validators stand ready for when a real loader wires in |

## D. Verified CONFORMANT (honest negatives)

- **No OOB on any matmul path** — scalar, tiled, grouped, AVX2 all run
  `validate_*` exact-length checks (`x.len() == m*k`, `packed_w.len()
  == n*packed_len(k)`, `scales.len() == n` or `n*groups`, `c.len() ==
  m*n`) computed through `checked_mul_len`; every slice index is
  provably `< len` post-validation. Crafted dims fail closed with
  `Err(InvalidLength)`/`*Overflow*`.
- **Tile-bound arithmetic cannot overflow** — `m_start + tile.m` etc.:
  the loop only advances when `tile.dim < dim`, and `dim` is bounded
  by real slice lengths (< isize::MAX); induction gives `start+tile <
  2*dim < 2^62` — no wrap, no panic.
- **Grouped `start + group_size` cannot overflow** — continuation
  requires `start < row.len()`; `groups>1` implies `group_size <
  row.len()`; sum bounded by `2*len`.
- **Forged `PlatformFeatures` cannot reach SIMD** — the public AVX2
  functions re-run `runtime_x86_avx2_fma_available()` inside
  `*_after_validation` *after* trusting caller-supplied features for
  validation; a fabricated `avx2:true` gets `Err(UnsupportedKernel)`
  on any non-AVX2 host — the unsafe invariant is asserted at the gate,
  not assumed.
- **CPUID/XGETBV sequence is spec-correct** — leaf 7 reads gated on
  `max_leaf >= 7`; `_xgetbv` gated on `xsave && osxsave` (ECX 26/27);
  XCR0 masks require x87+SSE+YMM for AVX2 and additionally
  opmask+ZMM_HI256+HI16_ZMM for AVX-512 — matches Intel SDM. (The
  *location* of the call is the F-MTCORE-1-4 problem, not the
  sequence.)
- **No partial-write exposure** — validators precede every store;
  `k==0` arms write the whole `c`; `quantize` zeroes the packed span
  before the `max_abs==0` early return; dequantize writes
  `out[..k]` densely.
- **`groups_per_row` fail-closed on zero** — `Err(InvalidGroupSize)`
  precedes the division.
- **`expand_i4_row_to_i8` exact-length on both buffers** — `==`
  checks, odd-`k` high nibble correctly ignored (even→low convention
  matches the GGML row layout the port targets).
- **Zero heap** — no `Box`/`Vec`/`alloc::` use in any production path;
  the smoke consumer is fixed arrays; contract §4.2 holds.
- **Alias safety by construction** — `&mut` exclusivity; no
  `unsafe from_raw_parts` anywhere in the crate.

## E. Reproduction notes

- **F-MTCORE-1-1 (source-level):** `quantize_row_symmetric_i4(&[1.0],
  &mut [])` → `assert!` panic `packed output too small for INT4 row`;
  `get_i4(&[0u8], 5)` → slice-index panic — neither returns `Err`.
- **F-MTCORE-1-2 (host arithmetic):** `dot_u8_i8_reference(&[255u8;
  70000], &[127i8; 70000], &mut acc)` → release wraps past
  `i32::MAX` (sum ≈ 2,268,490,000 > 2,147,483,647), debug panics.
  `sum_i8_reference(&[-128i8; 17_000_000])` → wraps.
- **F-MTCORE-1-3 (source-level):** tail `result +=` is a plain `i32`
  add — divergence visible on any `(len % 64) != 0` input large enough
  to saturate a lane; requires `--features avx512-vnni` to compile.
- **F-MTCORE-1-4 (host-observable):** instrument the four
  `__cpuid_count`/`_xgetbv` sites — `matmul_f32_i4_rows_auto_into`
  emits ≥4 CPUID-class instructions per call.
- **F-MTCORE-1-5 (host-observable):** `matmul_f32_i4_rows_into` (scalar)
  vs `matmul_f32_i4_rows_avx2_fma_unchecked` (compiled with `avx2`) on
  a large `k` differ in last-ulp bits — association order, not a bug
  in either loop.
- **F-MTCORE-1-6..10 (source pins):** anchors asserted verbatim in
  `r_mtcore_audit1.rs`; no state change required.

## F. Pins

`kernel/tests/r01a-host/src/r_mtcore_audit1.rs` (+`pub mod
r_mtcore_audit1;` at lib.rs END) — code-verbatim pins: report shape +
verdict cells + all ten finding ids; `| audit-mtcore-1 |` ledger-END
row + sidecar fields; own-mod-LAST; the F-MTCORE-1-1 assert/index
anchors (`assert!` on `packed.len() >= required`, `out.len() >= k`,
`packed[index / 2]`); F-MTCORE-1-2's `sum += (x_val as i32) *
(w_val as i32)` / `raw_dot - correction`; F-MTCORE-1-3's
`result += (x_u8[i] as i32) * (w_i8[i] as i32)` beside
`_mm512_reduce_add_epi32`; F-MTCORE-1-4's `__cpuid_count(7, 0)` +
`_xgetbv(0)` + the `detect_runtime_platform_features` callsites in
both auto dispatchers; F-MTCORE-1-5's `_mm256_fmadd_ps` lane arm vs
the scalar `acc +=`; F-MTCORE-1-6's `debug_assert!((INT4_MIN..=
INT4_MAX)` + `& 0x0f`; F-MTCORE-1-7's assert-before-`groups_per_row`
ordering in both grouped doors; F-MTCORE-1-8's infallible
`Ok(packed_len(values))` body + `.unwrap()` sites; F-MTCORE-1-9's
README `TensorView`/`matmul_f32` block vs the absent exports + the
manifest "prefers AVX-512 VNNI" line vs the Auto arm's absence of a
512 selection; F-MTCORE-1-10's `portable = []`/`int4 = []`/
`cache-tiling = []` feature table + zero `cfg(feature = "portable")`
gates; and the conformant anchors (validator exact-length checks,
`checked_mul_len`, `groups_per_row`'s zero refusal, the runtime
re-gate inside `after_validation`, leaf-7/XGETBV gating order).

## G. Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test
  --manifest-path kernel/tests/r01a-host/Cargo.toml` — green at
  baseline and post-pins (counts in the sidecar).
- `tools/check-abi-freeze.sh` — PASS.
- `cargo check -p veridian-kernel --target x86_64-unknown-none` —
  clean; **zero kernel/src bytes moved** (report + pins + ledger +
  sidecar only — audit lane).
- Verbatim tails in the sidecar
  `kernel/logs/solo-integration/audit_mtcore_1.cmd.txt`.
