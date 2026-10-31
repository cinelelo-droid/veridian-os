# CORR-W10-DDENV-EFFECTIVE-SCOPE — corrective leg

Lane `corr/w10-ddenv-effective-scope` closes the two nit findings of
review `rev/w10-ddenv-effective-scope` (`docs/reviews/REVIEW_W10_DDENV_EFFECTIVE_SCOPE.md`
— verdict **SOUND 0c/0M/0m/2n**, REVIEW PR #123 against impl PR #120 @
`f6f2d72bf`) at the merged head: `origin/wave1/integration` @`b220e1b3a`
unioned in FIRST (exp-irq chain fused), union-resolved, census cells
re-derived at the fused tip.

## Findings

- **F-W10D-REV-1 (n)** — the recount annotations misattributed the
  +28 per-file split: both sites claimed `iommu_wiring +19, space.rs
  +2, inventory_fill +7` where the merge-base numstat nets
  `+19/+1/+8` (gross 9i8d / 9i1d / 19i0d). Fixed at both annotation
  sites — lib.rs `recount:kernel_loc`'s `158_698` arm comment and the
  impl sidecar's EXPECTED-RED now read `space.rs +1, inventory_fill
  +8`. The total +28 and the cell `158_698` re-measure truthful at the
  lane head and were left untouched.
- **F-W10D-REV-2 (n)** — the impl sidecar's EXPECTED-RED enumerated
  the census-literal classes and the re-aimed `r_m38_2` set but never
  named `r_wave4_corr_rev1::m38_2_ddenv_dispositions_hold` — the one
  NON-census sibling pin the row-13 consumption flips red by design
  (it freezes the deferred cell's old verbatim fill line
  `entry.has_dma_scope = ...is_some() as u8`; its re-aim at merge is
  integrator-owned). The sidecar's EXPECTED-RED now names it with the
  reason.

Both `defect_n_w10d_rev*` pins flip green via the artifact fixes —
zero edits to the review file's defect tests.

## Merge + re-aim record

- `git merge origin/wave1/integration` union-resolved: TRACK-U ledger
  rows, abi-freeze manifest + ABI-FREEZE-1.0.md records, and lib.rs
  END decls take HEAD-then-incoming order (rev-w10 chain, then the
  exp-irq chain); MODS/ROWS tables unioned sorted.
- Census re-derived at the fused tip: kernel/src live recount
  **159,463** / 248 files — lib.rs `recount:kernel_loc` first-arm
  prepend `159_463`; R0_14 cluster cells marked
  `Re-aim (merge-corr-w10-ddenv-effective-scope)`: cap/ 18,274 (+1),
  loader/ 920 (+8), platform/ 42,671 (+19), total 159,463 (+28).
- TRACK-U +1 END row (537 -> 538); impl/rev Evidence cells amended;
  `r_w10_ddenv_effective_scope.rs`'s `rows, 533` literal
  integrator-re-aimed to 538 (impl-lane census cell — the
  equal-or-greater convention). Sibling census literals drift
  expected-red (classified, not chased); the rev file's own `rows,
  534` literal rides at its head value per review-lane convention.

## Gates

```
cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> \
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib
bash tools/check-abi-freeze.sh
cargo check -p veridian-kernel --target x86_64-unknown-none
```

Verbatim tails in `kernel/logs/solo-integration/corr-w10-ddenv-effective-scope.cmd.txt`.
