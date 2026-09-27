# REVIEW-MTCORE-R1 — adversarial review of the mtcore-r1-corr corrective

Date: 2026-09-27. Branch `rev/mtcore-r1` off `hoplite/parion-f1e092d0`
tip `6388010f` (the corrective merge itself; corrective commit
`8de5688a` "mtcore-r1-corr: ×6"). Review lane — findings filed, no
code fixed (pin file + this report + ledger row + sidecar only; zero
kernel/src, zero crates/, zero assist_engine/ source bytes moved).

Under review: the mtcore-r1-corr corrective's claim list
(`docs/corr/A-MTCORE-1-CORRECTIVE.md` amended cells + commit
`8de5688a`) — 6/6 findings of REVIEW-MTCORE-1 claimed FIXED on
`crates/microtensor-core` (the int4 weight-only tensor core, 18 files
/ 3,460 LoC post-merge) plus `assist_engine/decode/src/stub.rs`
(455→526 LoC): R-1 per-lane `dpbusds` parity in the reference arms,
R-2 `dispatch.rs` bool census comment, R-3 `smoke.rs` panic channels,
R-4 the second (uncached) host-feature detector, R-5 the F-8 call-site
census, R-6 `WeightPlan::for_config`/`quant_rows` unchecked
arithmetic.

Review under closure: `docs/reviews/REVIEW-MTCORE-1.md`
(mtcore-rev-1, REVISE 0c/0M/1m/5n).

Verdict: **REVISE** — `0c/0M/0m/2n` (0 critical / 0 major / 0 minor /
2 notes). **All six claimed closures verify at mechanism level**, and
the R-1 fix is real parity — not a doc downgrade: this lane ran a
three-way differential on **genuine `_mm512_dpbusds_epi32` silicon**
(host is Emerald Rapids with `avx512_vnni` + OS ZMM state; the crate's
`avx512-vnni` feature compiles under rustc 1.97.1), comparing the
production `dot_u8_i8_vnni_unchecked` hardware path, the new
`dpbusds_lane_fold` reference, and an independently-written spec model
(i64-widened lanes with per-step clamping — structurally different
from the crate's i32 saturating machine): **1,316 cases bit-identical
including the review's −1 counterexample and single-lane i32::MAX
saturation**. The two notes are doc-precision/dead-defensiveness
residue on the new code itself, neither reachable from input.

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|---------------------------|------------------|
| R1R-MTCORE-1 | note | `crates/microtensor-core/src/quant/vnni.rs:199` | **`sum_i8_reference`'s doc cites a symbol that exists nowhere**: "bit-for-bit identical to `sum_i8_vnni_unchecked`" — there is no such function in-tree (the only hardware fn is `dot_u8_i8_vnni_unchecked`; no VNNI sum path exists). The semantic claim is defensible — an all-ones-activation `dpbusds` would produce exactly this machine — but the cited identifier is a phantom, of exactly the doc-precision class this lane chain files (cf. R-MTCORE-1-2's bool census). | Reword to name the all-ones-`dpbusds` machine, or `dot_u8_i8_vnni_unchecked` with a ones vector. |
| R1R-MTCORE-2 | note | `crates/microtensor-core/src/quant/vnni.rs:155-165` | **`clamp_i64_to_i32`'s Err arm is a dead wrong-sign fallback**: after the `> i32::MAX` / `< i32::MIN` guards, `i32::try_from(value)` cannot fail — yet the `.unwrap_or(i32::MAX)` arm names `MAX`, which would be the wrong-sign answer for any hypothetical below-MIN value if the guards ever weakened. Unreachable today, no panic channel (`unwrap_or` not `unwrap`), zero production reach — filed because a dead arm that returns a plausible-but-wrong value is a landmine, not a safety net. | `i32::try_from(value).unwrap_or_else(|_| i32::MIN)`… or restructure so no Err arm survives the guards. |

## Finding dispositions (the six claimed closures)

**R-MTCORE-1-1 (minor → VERIFIED CLOSED, at the strongest reading).**
`dpbusds_lane_fold` (`vnni.rs:135-152`) emulates the architected
regime bit-for-bit: sixteen `i32` lanes, each 64-byte chunk
contributes one exact four-product quad per lane (quad ≤
`4·255·128 = 130,560`, always i32-exact), per-lane `saturating_add`
accumulate, a 16-lane `saturating_add` fold, then a per-element
saturating tail. All three arms consume it: `dot_u8_i8_reference`
(:176-191), `sum_i8_reference` (:201-203),
`dot_u8_i8_zero_point_corrected_reference` (:215-228, composition
`i64::from(raw_dot) - i64::from(zp) * i64::from(sum_w)` then
`clamp_i64_to_i32`). The hardware path
(`backends/avx512_vnni.rs:199-210`) is the same regime: loadu 64B
chunks → `_mm512_dpbusds_epi32` → `_mm512_storeu_si512` spill +
`saturating_add` fold + saturating scalar tail — verified
source-level, then **proven on the instruction itself**.

Differential evidence (scratch crate `/tmp/mtcore-r1-rev`, feature
`hw = microtensor-core/avx512-vnni`, release build):

- **hardware-differential**: 1,316 cases — random lengths 0..515,
  tails 1..63, adversarial value extremes (u8 0/255, i8 −128/127),
  the review's 20,000-chunk counterexample — `vnni_unchecked` ==
  `dot_u8_i8_reference` == independent spec, every case. −1 answer
  reproduced on real silicon.
- **saturation regimes**: 21/21 — single-lane MAX accumulate (lane
  saturates mid-stream, fold clamps to MAX), single-lane MIN,
  all-lanes MAX/MIN, counterexample (−1), alternating ±130,560
  quads — all bit-identical across the three machines.
- **differential-fuzz (default build, no hw feature)**: 1,320/1,320
  spec-identical; typed-refusals 19/19; weight-plan probes 6/6.
- The crate's own new tests
  (`dot_u8_i8_reference_matches_per_lane_dpbusds_saturation`,
  `sum_i8_and_zp_reference_track_per_lane_saturation`) pin the −1
  and 20,399,999 answers; the claimed RED-first evidence is
  consistent with the code shapes (old arm probes reproduced
  −20,400,000 in this lane's harness).

i32-accumulate wrap is unreachable by construction (quad bound),
and unaligned/tail lengths are handled by the saturating
element-wise tail in both regimes. **The F-2/F-3 parity cell is now
literally true.**

**R-MTCORE-1-2 (note → VERIFIED CLOSED).** `dispatch.rs:52-53` now
reads "ten `bool`s … bits 0..=9 hold the fields" — matching
`pack_platform_features`' ten writes through bit 9
(`x86_avx512_os_support`).

**R-MTCORE-1-3 (note → VERIFIED CLOSED).** `smoke.rs` is byte-clean:
`groups_per_row(k, group_size)?` propagates, both census checks are
typed `SelfTest{name:...}` refusals (`smoke:groups-per-row`,
`smoke:grouped-scales`), the `#[cfg(test)]` door returns
`Result<(), MicroTensorError>` — zero `unwrap`/`expect`/`assert`/
`panic` bytes file-wide (awk-scanned outside test code, then
grep-confirmed). The `llm_agent` wrapper matches on the existing
`Result` signature — unchanged compile-compat.

**R-MTCORE-1-4 (note → VERIFIED CLOSED, routed).**
`detect_host_features` is deleted from `features.rs`;
`runtime_x86_avx512_vnni_available()` reads
`dispatch::detect_runtime_platform_features()` like every other
gate — crate-wide `is_x86_feature_detected!` source count is now 0
(the one textual hit is in the contract .md). The detect-once cache
itself is race-correct: `DETECTED_PLATFORM_FEATURES` publishes via a
**single** `store(pack(..) | FEATURES_VALID, Release)` — no torn
window where the valid bit precedes the payload — and
`load(Acquire)` pairs it. Racing first-callers each run one
read-only CPUID+XGETBV and store the identical word — benign-once,
documented. CPUID leaf-7 read is gated by `max_leaf >= 7`; XGETBV
runs only under xsave+osxsave — no `#GP`/`#UD` surface.

**R-MTCORE-1-5 (note → VERIFIED CLOSED).** `A-MTCORE-1-CORRECTIVE.md`
F-8 cell now names **eight** bare `packed_len(k)` sites
(`scalar.rs` ×4, `tiled.rs` ×2, `avx2.rs` ×2) with the miscount
explicitly recorded; merged-truth grep confirms 8 sites, no
surviving `checked_packed_len`.

**R-MTCORE-1-6 (note → VERIFIED CLOSED).**
`WeightPlan::for_config` `checked_*`-verifies every inner product:
`nq`/`nkv` heads×dim, each `rows * packed_len(k)` term via a closure
returning `Option`, per-layer `checked_add` accumulation,
`dim * (2·n_layers + 1)` gamma, all totals `checked_*` to
`WeightArenaTooSmall`. `fabricate`'s `quant_rows` returns
`Result<(), DecodeError>` over `get_mut`/`checked_*` indexing — the
`packed[p_off + r*row_packed ..]` slice panic leg and
`.expect("dst is packed_len(k)")` are both gone. Probes: crafted
`n_layers = usize::MAX/4` refuses typed `WeightArenaTooSmall`;
normal plans still fabricate. `layer_offsets`/`head_w_packed` keep
unchecked arithmetic — legitimately: they recompute products of the
same cfg fields already bounded by `for_config` (which `fabricate`
must pass first), so a config that reached them has all products
below `usize::MAX` already. `kv_per_token`'s
`n_layers·kv_heads·head_dim` is likewise bounded by the checked
`n_layers·per_layer_packed` ≥ `n_layers·nkv` chain.

## Earlier closures — still hold

- **F-1 panic surface**: crate-wide scan — zero panic bytes outside
  `#[cfg(test)]` in microtensor-core (the R-3 fix made this
  literally true, not just door-level).
- **F-4 detect-once**: strengthened — now a single detector, period.
- **F-5 Deterministic arm** (`SCALAR_REFERENCE_INFO`), **F-6
  `InvalidValue` refusals**, **F-7 `groups_per_row` ordering**,
  **F-8 `packed_len` infallible + census**, **F-9/F-10 docs/manifest
  honesty**: all on files this merge did not touch (or touched only
  at the named cells) — re-verified present.
- **Re-aim integrity**: the 15 re-aim markers in
  `r_mtcore_rev1.rs` (9), `r_mtcore_audit1.rs` (2),
  `r_mtcore_corr.rs` (2), `r_llm_audit1.rs` (2) are equal-or-stronger
  — defect needles flipped onto the fixed shapes plus new
  positive anchors; no assertion weakened or deleted (diff-audited).
- **Zero kernel/src bytes**: merge stat confirms; the corrective's
  own recount pins (18/3,460; stub 526; kernel 246/148,753/574/138)
  hold on this tree.

## Reach caveats (unchanged, honest)

`avx512-vnni` is enabled by no in-tree Cargo.toml, and
`FutureX86Avx512VnniInt4`'s `is_implemented() == false` keeps the
door unreachable through `DispatchPolicy` — the parity is proven but
dormant, which is the correct posture for a kernel-side reference
crate.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib` —
  5,507/0/19 baseline green pre-edit; post-edit tail in sidecar.
- `cd /tmp/mtcore-test && cargo test` — 62/0 (60 + 2 new per-lane
  probe tests).
- `bash tools/check-abi-freeze.sh` — PASS.
- `cargo check -p veridian-kernel` — clean.
- Scratch differential (`/tmp/mtcore-r1-rev`): default 1,366/0;
  `hw` build +1,316 hardware-differential — 2,682/0 total.

## Lane artifacts

`kernel/tests/r01a-host/src/r_mtcore_r1_rev1.rs` pins + `pub mod
r_mtcore_r1_rev1;` at lib.rs END; `successor_admits` MODS insert
`"r_mtcore_r1_rev1"` (sorted between `"r_mtcore_r1_corr"` and
`"r_mtcore_rev1"`), ROWS insert `"| mtcore-r1-rev-1 |"` (sorted
between `"| mtcore-r1-corr |"` and `"| mtcore-rev-1 |"`); `|
mtcore-r1-rev-1 |` row at `## U-ledger` END; sidecar
`kernel/logs/solo-integration/mtcore-r1-rev-1.cmd.txt`. No re-aims
required of prior files — every END-reaching reader already carries
the `successor_admits` hatch; this lane moves zero source bytes
anywhere.
