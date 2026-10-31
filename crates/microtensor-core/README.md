# MicroTensor Core — VeridianOS Ring 3 Export

A minimal, `no_std`-compatible tensor computation core for quantized inference (INT4 weight-only), designed for integration into VeridianOS userland (`llm_agent`).

## Objective

Provide a clean, dependency-free Rust crate containing:
- **Scalar f32** matmul (reference implementation)
- **INT4 weight-only** quantization (pack/unpack, symmetric quantization, grouped scales)
- **Cache tiling** (portable, cache-friendly tiled matmul)
- **Dispatcher/backend policy** (runtime feature detection, safe fallback)
- **AVX2/FMA backend** (feature-gated, runtime-gated via CPUID + OSXSAVE + XCR0)
- **AVX-512/VNNI backend** (feature-gated, disabled-by-default, experimental placeholder)
- **Embedded smoke test** for VeridianOS integration validation

## Features

| Feature | Default | Description |
|---------|---------|-------------|
| `portable` | ✅ | Compatibility label — **gates no code**; scalar + tiled kernels are always compiled |
| `int4` | ✅ | Compatibility label — **gates no code**; the INT4 quantization API is always compiled |
| `cache-tiling` | ✅ | Compatibility label — **gates no code**; the tiled kernel is always compiled |
| `avx2` | ❌ | AVX2/FMA backend (x86_64, runtime-gated) — the only code-gating feature with `avx512-vnni` |
| `avx512-vnni` | ❌ | AVX-512 VNNI backend (x86_64, experimental; never auto-selected — see below) |
| `std` | ❌ | Enable `std` for host feature detection / tests |
| `alloc` | ❌ | Compatibility label — **gates no code**; present so consumer feature lists resolve |

**Default features**: `portable`, `int4`, `cache-tiling`  
**AVX2/AVX-512 are NOT enabled by default** — they require explicit opt-in and runtime validation.
`portable`/`int4`/`cache-tiling`/`alloc` are no-op labels kept for consumer manifests; they cannot be used to shrink or expand the compiled API surface.

## Quick Start

```bash
# Portable only (no_std)
cargo check --no-default-features
cargo check --features portable,int4,cache-tiling

# With std (for host detection in tests)
cargo test --features portable,int4,cache-tiling,std

# AVX2 (requires x86_64 + AVX2 hardware + OS support)
cargo check --features portable,int4,cache-tiling,avx2

# AVX-512 VNNI (experimental)
cargo check --features portable,int4,cache-tiling,avx512-vnni
```

## API Overview

### Core Types
```rust
use microtensor_core::{
    BackendKind, KernelKind, DispatchPolicy, DispatchDecision,
    PlatformFeatures, KernelInfo, MicroTensorError, MicroTensorResult,
    run_microtensor_core_smoke,
};
```

### Dispatcher
```rust
use microtensor_core::dispatch::{select_kernel, detect_runtime_platform_features};
use microtensor_core::DispatchPolicy;

// Detection is a raw CPUID+XGETBV probe, computed once per process and
// cached in an atomic word — later calls read the cache (contract §9.3).
let features = detect_runtime_platform_features();
let decision = select_kernel(DispatchPolicy::Auto, features)?;
```

`DispatchPolicy` variants: `Auto` (fastest *implemented* kernel the host
supports — AVX2 when dispatchable, else portable-tiled; **never selects
AVX-512 VNNI**), `Deterministic` (always the sequential scalar kernel —
identical bits on every host), `PortableTiled`, `ScalarReference`,
`RequireAvx2`.

### Matmul (f32 × INT4 → f32)
```rust
// Auto-dispatch
let decision = microtensor_core::dispatch::matmul_f32_i4_rows_auto_into(
    m, n, k, &x, &packed_w, &scales, &mut c
)?;

// Explicit policy
let decision = microtensor_core::dispatch::matmul_f32_i4_rows_dispatch_into(
    DispatchPolicy::RequireAvx2, features, m, n, k, &x, &packed_w, &scales, &mut c
)?;

// Direct kernels (no dispatch): microtensor_core::api::*
//   matmul_f32_i4_rows_into / matmul_f32_i4_rows_tiled_into /
//   matmul_f32_i4_rows_grouped_scales_into
```

**Determinism**: `Auto` may pick the AVX2 kernel, which accumulates f32
lanes in a different order than the scalar kernel — results are not
bit-exact across hosts or policies. Use `DispatchPolicy::Deterministic`
(or `ScalarReference`) when bit-exact reproducibility is required.

### INT4 Quantization
```rust
use microtensor_core::quant::int4::{quantize_row_symmetric_i4, dequantize_row_i4, set_i4};

let scale = quantize_row_symmetric_i4(&f32_row, &mut packed)?;
dequantize_row_i4(&packed, k, scale, &mut f32_out)?;
set_i4(&mut packed, index, value)?;
```

All public quant/kernel entry points return `MicroTensorResult` and refuse
bad inputs (lengths, indices, value ranges, zero group size) with typed
`MicroTensorError` variants — they never panic on caller-supplied counts.

### Grouped Scales
```rust
use microtensor_core::quant::groups::groups_per_row;
use microtensor_core::quant::int4::{quantize_row_symmetric_i4_grouped, dequantize_row_i4_grouped};

let groups = groups_per_row(k, group_size)?;
quantize_row_symmetric_i4_grouped(&row, group_size, &mut packed, &mut scales)?;
dequantize_row_i4_grouped(&packed, k, group_size, &scales, &mut out)?;
```

### Smoke Test (for VeridianOS integration)
```rust
use microtensor_core::run_microtensor_core_smoke;

fn main() {
    match run_microtensor_core_smoke() {
        Ok(()) => println!("[LLM][MT] microtensor core smoke passed"),
        Err(e) => panic!("smoke failed: {}", e),
    }
}
```

## VeridianOS Integration

The crate already lives in-tree at `crates/microtensor-core` as a workspace
member. Consumers depend on it by path:

```toml
[dependencies]
microtensor-core = { path = "../crates/microtensor-core", default-features = false, features = ["portable", "int4", "cache-tiling"] }
```

Call the smoke test during consumer initialization:

```rust
use microtensor_core::run_microtensor_core_smoke;
run_microtensor_core_smoke().expect("microtensor core smoke");
```

## AVX2/AVX-512 Activation Policy

**DO NOT ENABLE** `avx2` or `avx512-vnni` features until VeridianOS validates:
- Per-thread FPU/SIMD state save/restore (`XSAVE/XRSTOR`)
- XCR0 bits (YMM for AVX2; opmask/ZMM_HI256/HI16_ZMM for AVX-512)
- Kernel-provided feature proxy — **future work**: today detection is a raw
  CPUID+XGETBV probe executed once per process and cached atomically
  (contract §9.3); the proxy plugs into the same `detect_runtime_platform_features` seam

## Requirements

- **Rust**: 1.70+ (2021 edition)
- **no_std** compatible (core only)
- **No mandatory dependencies** (zero-dep)
- **No heap allocation** in hot path (caller provides buffers)

## Testing

```bash
# All tests (portable)
cargo test --features portable,int4,cache-tiling,std

# Specific test suites
cargo test scalar_matmul --features portable,int4,cache-tiling
cargo test int4 --features portable,int4,cache-tiling
cargo test tiled --features portable,int4,cache-tiling
cargo test dispatch --features portable,int4,cache-tiling
cargo test smoke --features portable,int4,cache-tiling
```

## Limitations

- No `f16`/`bf16` support (f32 accumulation only)
- No async/batched API (single matmul per call)
- No weight prepacking helper (caller packs INT4)
- AVX-512 VNNI kernels compile under `avx512-vnni` but no `DispatchPolicy`
  can select them (`FutureX86Avx512VnniInt4` is never dispatchable)
- `Auto` results are not bit-exact across hosts (see Determinism above)
- No built-in logging (smoke test returns `Result`, caller prints)
- No dynamic dispatch overhead in hot path (monomorphized per backend)

## License

MIT OR Apache-2.0