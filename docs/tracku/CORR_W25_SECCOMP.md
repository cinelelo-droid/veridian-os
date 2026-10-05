# CORR-W25-SECCOMP -- corrective addendum for W25-SECCOMP

Lane `corr-w25-seccomp` closes the three findings of the hostile
review `rev-w25-seccomp`
(`docs/reviews/REVIEW-W25-SECCOMP.md`, verdict REVISE --
1c/0M/0m/2n; the review merged at `6e1dc64f5` into
`wave1/integration`, and this lane branched off
`origin/wave1/integration` tip `e84a710c5`). The review's
`defect_*_w25sc_rev{1,2,3}` pins in
`kernel/tests/r01a-host/src/r_rev_w25_seccomp.rs` assert the
corrected states; the pins and the review doc's findings are
untouched (closure is the append-only `## Corrective addendum
(corr-w25-seccomp)` section of the review doc).

## Finding -> fix map

| id | sev | defect pin (untouched) | closure |
|---|---|---|---|
| F-W25SC-REV-1 | C | `defect_C_w25sc_rev1_stage_span_band_denies` | Integrator-owned, healed before this lane's base: `init/src/loader.rs` carries `limit: 4051` live and the prov chain's END entry (`Re-aim (integrator, rev-w25-ipv6 F-1)`) records the merged tip's real FEATURED union measure -- 146 PT_LOAD pages (120+15+11) + 16 stack + DDENV = demand 163, band 3888..4051 inside fence headroom 4051..4096 -- so the band holds the union (3888 + 163 = 4051). Honest account: the defect pin froze the intermediate heal literal (`limit: 4048` / `demand 160`) that this re-aim superseded, so it reads red at both ends of this lane's paired diff; integrator-owned supersession, re-aim not owed by this lane, pin untouched per the zero-edits rule. Verified via `corr_rev1_stage_span_healed_integrator_side`. |
| F-W25SC-REV-2 | n | `defect_n_w25sc_rev2_tracku_test_count` | `TRACK-U-NATIVE-USERLAND.md`: the `\| w25-seccomp \|` row recorded "8 tests" while the committed pin module compiles nine `#[test]` fns -- the row now records "9 tests". Verified via `corr_rev2_tracker_test_count` (re-derives the module count and asserts the row). |
| F-W25SC-REV-3 | n | `defect_n_w25sc_rev3_kil_comment_falsified` | `tools/linux-guest/src/w25-seccomp-init.c`: the header's kil bullet labelled the leg `SCMP_ACT_KILL` (0x00000000 thread-kill) where program K encodes SECCOMP_RET_KILL_PROCESS (0x80000000) for geteuid/107, and predicted a coredump "st=0x9f" where the committed carrier records `w25sc kil st=0000001f wif=1 sig=31 crd=0 ok=1` at :37985 (SIGSYS=31 WIFSIGNALED, coredump bit clear). The bullet and the kil section banner now name SECCOMP_RET_KILL_PROCESS and record the wire's real status. Verified via `corr_rev3_kil_comment_records_wire` (re-anchors program K + carrier :37985). |

## Defect-pin status

- `defect_C_w25sc_rev1_stage_span_band_denies` -- RED at both
  ends: it asserts the intermediate heal literal
  (`limit: 4048`, `demand 160`) the integrator's ipv6-F-1 re-aim
  superseded with `4051`/`163`. The asserted surface is healed
  past the pin's expectation; re-aiming the pin is
  integrator-owned (zero edits to the review pin file).
- `defect_n_w25sc_rev2_tracku_test_count` -- GREEN: the impl
  row records the real count.
- `defect_n_w25sc_rev3_kil_comment_falsified` -- GREEN: zero
  `SCMP_ACT_KILL`, zero `st=0x9f` remain in the persona source.

## Discipline kept

- Record-class fixes only: a ledger count and persona comments.
  No carrier re-emit is owed (the emitted initramfs bytes are
  comment-blind) and no FEATURED union ELF re-measure is owed --
  no ELF input moved (the persona .c is a guest payload source,
  not a union member; live 3888/4051/163 unchanged, no `init`,
  `vmm_smoke`, payload, or toolchain byte in the lane delta).
- Zero `kernel/src`, `shared`, `init`, `libveridian`,
  `vmm_smoke` bytes; the only `tools` delta is the F-3 site;
  the frozen review pin file is byte-identical
  (`corr_scope_declared_surfaces` diffs `merge_base..HEAD`).
- US-ASCII on every touched surface; `rustfmt --edition 2021`
  on the pin file only.

## Gates

- Paired base/head host suite from /tmp:
  `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml
  --lib` -- comm-diff = the two nit defect pins flip green +
  this lane's own newly-red classification; logs +
  failed-sorted lists under `kernel/logs/corr-w25-seccomp/`
  (expected-red class enumerated in
  `kernel/logs/solo-integration/corr-w25-seccomp.cmd.txt`).
- `bash tools/check-abi-freeze.sh` -- PASS.
- PR base `wave1/integration`.
