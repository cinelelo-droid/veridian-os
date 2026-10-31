# VeridianOS Ring 3 Integration Contract — MicroTensor Core

## 1. Status
- **Integration readiness**: This document formalizes the technical assumptions of isolation and coupling required by the Core team before beginning direct integration.
- **Not a live integration**: No production environment has yet been emulated or compiled from these manifests in the final OS.
- **No code sharing**: There is no active repository sharing; this depends on validation of manifests and checklists presented here.

## 2. Permitted API Surface (Portable Ring 3)
The architecture-agnostic export guarantees unconditional backward compatibility without relying on hardware-assisted dispatch. The only APIs the VeridianOS Ring 3 host may assume are unbreakable:
- `quant::int4::*` (restricted to safe pack/unpack of packed dimensions)
- `quant::groups::groups_per_row`
- `kernels::scalar::*` (absolute deterministic reference)
- `kernels::tiled::*` (portable cache-tiling optimization base)

## 3. Conditional Surface (Feature-Dependent)
Performance injection via vectorization explicitly requires guarantees provided by the operating system, and cannot be forced unsafely (unsafe runtime emulation):
- `dispatch::*`: Only activatable if the OS environment guarantees a safe response (feature proxy) immune to poisoning or segfault on hosted CPUs (container isolation).
- `backends::avx2::*`: Runtime licensing mandates that Ring 3 proves possession of FPU, real hardware SIMD, and support for saving/restoring parallel registers (`XSAVE/XRSTOR`) without corruption on context switch.
- `backends::avx512_vnni::*`: Expressly forbidden from being invoked in production for now.

## 4. Requirements Imposed on VeridianOS Consumer
Any wrapper integrated over the core must satisfy the following structural vectors:
- The wrapper must compile natively in `#![no_std]`.
- No structure on the critical path may allocate dynamically, banning `Box`, `Vec`, and mandatory `alloc`.
- Allocation and memory guarantees (buffers) and alignment transit exclusively to the *caller's* responsibility.
- FP32 matrices are standardized; weights operate in INT4 packed array format; scale requires per-row support (1D scale) or `grouped scales`. Output always accumulates into pre-allocated `f32` buffer.

## 5. Security and CPU State Requirements
The core trusts hardware responsibility to the adjacent environment (OS/kernel loader):
- `scalar` and `tiled` use no explicit AVX/SIMD intrinsics and do not require YMM/AVX2, but continue to operate on `f32`. The Ring 3 environment must guarantee floating point is available and that the FP/SSE state required by the ABI is preserved across context switches.
- AVX2 activation requires coupled support: compatible chip + flag authorized in XCR0.
- CPUID emitted directly (original dispatcher) may reveal vector hardware that the *loader* chose to hide/confine; therefore, the feature detection architecture sponsored by the VeridianOS Kernel is prioritized.

## 6. Invariants
The core assumes as inviolable laws:
1. Scalar is perennial and always available.
2. Portable Tiled is static and cross-platform, always available.
3. AVX2 is expressly submissive and optional.
4. AVX-512 remains silenced (technical placeholder).
5. Complete prohibition of foreign dependencies (empty `[dependencies]` in core).
6. `--no-default-features` removes `std`; the smoke consumer demonstrates a portable path without `alloc`/`Vec`/`Box`.

## 7. Minimum Pre-Export Criteria
The cut (branch/export) of the library does not advance to Ring 3 without passing the following criteria:
- Lint pass: `cargo check --lib --no-default-features`
- Static isolation pass: `cargo check --manifest-path ./smokes/no_std_consumer/Cargo.toml`
- Unit tests for `scalar`/`tiled` smoke in green.
- Human review of L1 cache array alignment tolerances.
- Final policy definition on OS vs native CPUID feature passing for AVX2 control.

## 8. Exact Copy Instructions for VeridianOS

### 8.1 Destination Path
Copy the entire `veridianos-export/ring3-microtensor-core/` directory to:
```
veridian-os/crates/microtensor-core/
```

### 8.2 Workspace Registration
In `veridian-os/Cargo.toml`, add to `workspace.members`:
```toml
[workspace.members]
# ...
"crates/microtensor-core"
```

### 8.3 Consumer Integration (llm_agent)
In `veridian-os/crates/llm_agent/Cargo.toml`:
```toml
[dependencies]
microtensor-core = { path = "../crates/microtensor-core", default-features = false, features = ["portable", "int4", "cache-tiling"] }
```

### 8.4 Smoke Test Invocation
In `llm_agent` initialization code:
```rust
use microtensor_core::run_microtensor_core_smoke;

fn init_microtensor_smoke() {
    match run_microtensor_core_smoke() {
        Ok(()) => log::info!("[LLM][MT] microtensor core smoke passed"),
        Err(e) => panic!("microtensor core smoke failed: {}", e),
    }
}
```

## 9. AVX2/AVX-512 Activation Policy
**CRITICAL**: AVX2 and AVX-512 features MUST NOT be enabled until per-thread FPU/SIMD state is validated in VeridianOS.

### 9.1 AVX2 Prerequisites (Ring 0 + Ring 3 cooperation)
- VeridianOS kernel implements `XSAVE/XRSTOR` for YMM state in context switch
- XCR0 bit 2 (YMM) is set and maintained per thread
- Thread-local FPU/SIMD state tracking is operational
- Feature detection: today `detect_runtime_platform_features()` runs a raw CPUID+XGETBV probe once per process and caches it (see §9.3); a kernel-provided feature proxy is required before enabling `avx2` and plugs into the same seam

### 9.2 AVX-512 VNNI Prerequisites
- All AVX2 prerequisites plus:
- XCR0 bits 5 (opmask), 6 (ZMM_HI256), 7 (HI16_ZMM) set
- Kernel validates AVX-512 state save/restore
- **Currently disabled-by-default and experimental** — do not enable in production

### 9.3 Dispatcher Integration
`detect_runtime_platform_features()` does **not** use
`std::arch::is_x86_feature_detected!` — the crate is `no_std` first, so
detection is a raw CPUID+XGETBV probe (`backends::x86::detect_x86_runtime_features`).
As of the a-mtcore-corr corrective the probe result is **cached once per
process** in `dispatch::DETECTED_PLATFORM_FEATURES` (an `AtomicU64` with a
valid bit), so each process executes CPUID at most once and every later
call — auto-dispatch included — reads the cache. The cache seam is where a
future kernel-provided feature proxy plugs in. That proxy remains a
prerequisite for enabling the `avx2`/`avx512-vnni` features and MUST:
- Return cached feature flags from thread creation
- Respect container/virtualization feature hiding
- Replace the single raw-CPUID probe site (no per-call probing in Ring 3)

## 10. Userland-Only Guarantee
**MicroTensor Core is strictly userland (Ring 3).** It:
- Does not contain kernel code
- Does not require kernel privileges
- Does not perform hardware initialization
- Does not manage threads or memory
- Is designed for integration into `llm_agent` or similar userland components

## 11. Current Limitations
- No `f16`/`bf16` support (f32 accumulation only)
- No async/batched API (single matmul per call)
- No weight prepacking helper (caller must pack INT4)
- AVX-512 VNNI is a stub delegating to scalar
- No built-in logging (smoke test returns `Result`, caller prints)
- No dynamic dispatch overhead in hot path (monomorphized per backend)

## 12. Validation Commands (Run in VeridianOS after copy)
```bash
# Portable only (no_std)
cd veridian-os/crates/microtensor-core
cargo check --lib --no-default-features
cargo check --features portable,int4,cache-tiling

# With std (for host detection in tests)
cargo test --features portable,int4,cache-tiling,std

# AVX2 (only on supported hardware + OS)
cargo check --features portable,int4,cache-tiling,avx2

# AVX-512 VNNI (experimental, disabled by default)
cargo check --features portable,int4,cache-tiling,avx512-vnni
```

## 13. Sign-Off
This contract is valid for integration once the VeridianOS Core team acknowledges:
- [ ] Kernel FPU/SIMD state management is implemented
- [ ] Feature proxy syscall/interface is defined
- [ ] `llm_agent` integration point is identified
- [ ] No-std consumer test passes in VeridianOS build environment

---
*Generated from microtensor-core-sandbox export. Do not modify this document in the sandbox; update the source manifests and re-export.*