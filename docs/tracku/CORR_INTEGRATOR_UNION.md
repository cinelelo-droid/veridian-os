# CORR-INTEGRATOR-UNION -- corrective record

Lane `corr-integrator-union`, branched off `origin/wave1/integration`
tip `b911d7f1a` (the `rev-integrator-union` merge itself). Closes the
four n-class record findings of `docs/tracku/reviews/integrator-union.md`
(F-UNION-REV-1..4). Record/comment/ROWS-repack heals ONLY -- zero
kernel/src, vmm_smoke, init, tools, `init/src/loader.rs`, or any other
production byte; zero edits to the review pin file
`kernel/tests/r01a-host/src/r_rev_integrator_union.rs` or the review
doc's findings text. Every `defect_*` pin asserts its FIXED state and
flips green through these heals.

## F-UNION-REV-1 + F-UNION-REV-2: merge-provenance corrective table

One row per merge the review's narrative findings name: the merge SHA,
the false or absent claim verbatim, the committed change as read from
the tree, and the corrected provenance sentence.

| merge | claimed (verbatim) | actual committed change | corrected provenance |
| --- | --- | --- | --- |
| `a83d9fa47` (corr-w25-epoll-pwait2 landing) | "integrator heals: MERGE_BASE re-anchor + orphan diff3 markers removed" | A cosmetic `====`-banner tail restyle on the `corr-w25-fspick` END-decl comment line in `kernel/tests/r01a-host/src/lib.rs`: the banner's trailing `=` run trimmed 25 -> 18 `=`, and the `/* Re-aim (corr-w25-fspick): this lane's END decl */` comment glued onto the same line; plus a real `MERGE_BASE` re-anchor in `r_corr_w25_epoll_pwait2.rs`. No diff3 marker line existed at either parent. | The merge's message conflated a `====`-banner restyle + comment glue on the fspick END-decl line with a diff3-marker removal -- the marker claim is false; the banner restyle is what was committed. |
| `580f72c15` (w25-epoll-pwait2 landing) | (no disclosure -- message names only the lane contents) | Dropped a committed diff3 base-marker orphan line `||||||| parent of b423afeb2 (w25-epoll-pwait2: first epoll_pwait2 surface (nr 441))` carried at `.gitignore:2443` on the P2 graft, and dedup'd 4 duplicate MODS entries in the `successor_admits` table (`r_ext_vmcs_state`, `r_fabric_hygiene`, `r_fix_sched_idle`, `r_fix_cap_destroy` -- duplicated at P2, singleton at M). | Both silent heals were correct resolutions of real committed defects; this row is the disclosure the merge message lacked. |
| `f934b5f80` (rev-w25-process-madvise landing) | (no disclosure -- message names only the review contents) | Repeated the same silent dedup: its P2 graft still carried the 4 duplicate MODS entries (`r_ext_vmcs_state`, `r_fabric_hygiene`, `r_fix_sched_idle`, `r_fix_cap_destroy`) and M keeps one each. | The dedup recurred because the P2 branch predated 580f72c15's heal; likewise correct, likewise undisclosed until this row. |

F-UNION-REV-1 is additionally disclosed in place at
`docs/tracku/CORR_W25_EPOLL_PWAIT2.md` (banner restyle) and
F-UNION-REV-2 at `docs/tracku/W25_EPOLL_PWAIT2.md` (orphan +
duplicate-MODS dedup), each as an append-only
`## Corrective addendum (corr-integrator-union)` section on the lane
docs the healed merges landed.

## F-UNION-REV-3: stale anchor comments re-anchored in place

Both healed corr pins carried provenance comments naming superseded
anchors while their `MERGE_BASE` consts already held `ecefc4818` (the
true fuse parent -- the live integration tip P1 at each lane's union
merge). Comment text only; const bytes untouched.

- `kernel/tests/r01a-host/src/r_corr_w25_mempolicy_home.rs` -- the
  comment said the live merge-base was "re-anchored to the fuse parent
  `a83d9fa47`"; the const is `ecefc4818`. Comment now names `ecefc4818`
  (the true P1 of this lane's union merge `a4483279b`), with `a83d9fa47`
  retained only as the intermediate parent one union step earlier.
- `kernel/tests/r01a-host/src/r_corr_w25_mempolicy.rs` -- the comment
  said the live merge-base was "the pkeys merge `b0b3b029c`"; the const
  is `ecefc4818`. Comment now names `ecefc4818` (re-anchored at the
  mempolicy-home union fuse `a4483279b`), with `b0b3b029c` retained
  only as intermediate pkeys-merge history.

## F-UNION-REV-4: lib.rs ROWS pair-adjacency repack + signalfd dedup

`kernel/tests/r01a-host/src/lib.rs` `successor_admits` ROWS table
repacked so each named family's impl row is immediately followed by
its rev row then its corr row: `w25-bpf`, `w25-itimer`,
`w25-perf-event`, `w25-sched`, `w25-sendfile`, `w25-signalfd`,
`w25-futex`. The repack is a pure reorder -- every pre-existing row
survives verbatim (Re-aim comments included) -- plus exactly one
deletion: the duplicate `| w25-signalfd |` impl row seated after the
splice pair (first occurrence, before `| w25-signalfd-rev |`, kept).
The `| corr-w25-sched |` / `| corr-w25-signalfd |` rows moved from the
legacy corr- block to their family triads; `| corr-w25-fsync-dir |`
moved adjacent after `| w25-fsync-dir-rev |` (its own triad, freed by
the futex reseat). The tail-4 families the reviewed window seated
(`w25-epoll-pwait2`, `w25-fspick`, `w25-process-madvise`,
`w25-mempolicy-home`) already passed and are untouched. ROWS census:
1069 entries before, 1069 after (+1 `| w25-integrator-union-corr |`,
-1 duplicate `| w25-signalfd |`). Pre/post census diff at
`kernel/logs/corr-integrator-union/rows-census-diff.txt`.

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/r_rev_integrator_union.rs`
  -- the defect pins assert FIXED states and flip green only via the
  heals.
- Zero edits to the review doc's findings -- closure lives in this
  record and the append-only addenda on the two epoll-pwait2 lane
  docs.
- All heals are record/comment/ROWS bytes: one new record file, two
  append-only doc addenda, two comment rewrites inside healed pins,
  one ROWS reorder + one dedup, one sorted ROWS insert
  (`| w25-integrator-union-corr |` pair-adjacent after
  `| w25-integrator-union-rev |`, lane comment noting the repack).
- ZERO production bytes: no kernel/src, shared, libveridian, vmm_smoke,
  init, tools, pm, bootloader, or crates changes.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<isolated> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_rev_integrator_union`
  -- all 16 tests green (4 defect pins flipped, 12 re-derivations +
  own-record pins stay green).
- `bash tools/check-abi-freeze.sh` PASS.
- `rustfmt --edition 2021` on touched Rust files; US-ASCII on all
  authored surfaces.
- Verbatim tails + EXPECTED-RED classification in
  `kernel/logs/solo-integration/corr-integrator-union.cmd.txt`;
  evidence under `kernel/logs/corr-integrator-union/`.
