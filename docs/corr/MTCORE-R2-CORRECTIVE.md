# MTCORE-R2 Corrective — REVIEW-MTCORE-R1 findings

**Verdict: `findings-closed`** — both notes FIXED.

Lane: `mtcore-r2-corr` · branch `corr/mtcore-r2` · cut from
`rev/mtcore-r1` tip `1771a6cd` (carrying
`docs/reviews/REVIEW-MTCORE-R1.md`, verdict `REVISE` 0c/0M/0m/2n —
the adversarial review of `mtcore-r1-corr` merge `6388010f`,
corrective commit `8de5688a`). Scope: `crates/microtensor-core`
`quant/vnni.rs` only — a doc cite + a dead Err arm, +29 LoC
(doc/comment/test); zero `kernel/src` bytes, no public-surface
change, no new error variants.

Convention: one commit `mtcore-r2-corr: ×1`; the review's finding
pins in `r_mtcore_r1_rev1.rs` re-aimed IN PLACE at equal-or-greater
strength onto the fixed shapes (each carries a
`Re-aim (mtcore-r2-corr)` marker), the three crate-recount asserts
(`r_mtcore_audit1.rs` census + `r_mtcore_rev1.rs` / `r_mtcore_r1_corr.rs`
recounts) re-aimed to the new 18-file / 3,488-LoC truth with markers,
plus a new closure pin module `kernel/tests/r01a-host/src/r_mtcore_r2_corr.rs`
declared at lib.rs END. `successor_admits` MODS/ROWS sorted inserts;
`| mtcore-r2-corr |` ledger row at END; sidecar
`kernel/logs/solo-integration/mtcore-r2-corr.cmd.txt`.

## Dispositions

| finding | verdict | pre-fix anchor | post-fix anchor (this lane) | what landed |
| --- | --- | --- | --- | --- |
| R1R-MTCORE-1 (note) | **FIXED** | `quant/vnni.rs:199` doc: "bit-for-bit identical to `sum_i8_vnni_unchecked`" — a symbol existing nowhere in-tree | `:203-204` "bit-for-bit identical to `dot_u8_i8_vnni_unchecked` evaluated with an all-ones activation vector" | The cite now names the real hardware-path function. The claim was semantically true (the sum is the all-ones-activation `dpbusds` machine) but pointed at a phantom identifier — of exactly the doc-precision class this chain files. The review pin keeps a crate-wide `fn sum_i8_vnni_unchecked` absence census so the cite can't silently re-point at vapor. |
| R1R-MTCORE-2 (note) | **FIXED** | `clamp_i64_to_i32` (`vnni.rs:155-165`): after the `> i32::MAX` / `< i32::MIN` guards, `i32::try_from(value).unwrap_or(i32::MAX)` — the Err arm is unreachable and, if ever reachable on a below-MIN value, would answer the wrong-sign `i32::MAX` | `unwrap_or_else(|_| if value < 0 { i32::MIN } else { i32::MAX })` — the dead arm is now sign-correct | The guards still make the arm unreachable (proven by the unchanged bound shape); the fallback now saturates to the correct-sign bound on either side — a dead arm that can no longer lie. New crate test `clamp_i64_to_i32_saturates_by_sign` drives 11 cases: `i64::MIN`/`MAX`, `MIN−1`/`MAX+1`, exact boundaries, zero, ±1, and both in-range adjacent values. |

## Residuals / carries

- None. Both notes FIXED; no production-path behavior changed (the
  corrected arm was already unreachable; the doc cite was text only).
- Reach reminder, unchanged from the review: `avx512-vnni` is enabled
  by no in-tree Cargo.toml and `FutureX86Avx512VnniInt4` is
  unreachable via `DispatchPolicy` — the per-lane parity the fix
  sharpened remains proven-but-dormant.

## Caller impact

- None — `clamp_i64_to_i32` and `sum_i8_reference` signatures and
  semantics are unchanged; the Err arm was unreachable before and
  after. `llm_agent`/`assist_engine` callers are untouched.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib`
- `cd /tmp/mtcore-test && cargo test` (standalone copy — workspace
  `-Zbuild-std` E0152 is the known reason)
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel`
- `cargo check -p veridian-kernel -p veridian-shared -p shell -p
  userland_rt -p assistant`

Verbatim tails in `kernel/logs/solo-integration/mtcore-r2-corr.cmd.txt`.
