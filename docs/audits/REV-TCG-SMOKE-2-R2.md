# REV-TCG-SMOKE-2-R2 — hostile review of merged `corr/tcg-smoke-2-r2`

Reviewed object: merge `ed4625db` on `hoplite/parion-f1e092d0` (lane
squash `578f9696` — corrective closing REV-TCG-SMOKE-2-R1's 1m+2n;
pins `r_ts2_r2_corr.rs`, re-derived `r_rev_ts2_r1.rs` +
`r_tcg_smoke2_r1.rs`, gate `tools/check-boot-smoke.sh`, wire evidence
`kernel/logs/solo-integration/tcg-smoke-2-r2.serial.log` +
`tcg-smoke-2-r2.cmd.txt`) plus post-merge re-aims `f89ee7c2` +
`c0bd5d2f`. Read-only on production files. Merge fidelity verified:
`git diff 578f9696 ed4625db` on every lane-touched file is empty —
the lane's diff survived the merge byte-for-byte.

**Verdict: SOUND — 0c/0M/2m/4n.**

The three claims attacked all hold at mechanism level. **m-TS2R1-1
stays closed**: the r1 serial log's sha256 is recomputed by
`sha256sum` at test time over the committed file's bytes and bound
to a hardcoded literal (not a self-comparison). **n-TS2R1-1 stays
closed**: the tree-wide `b" state=live` census reads bytes so the
non-UTF-8 `kernel/src/test.rs` cannot hide a producer.
**n-TS2R1-2 stays bound**: the dup-pid bound dedupes whole rows
before extracting pids, so a re-asked `ps` stays legal. The two minors are an evidence-integrity residual on
the lane's own r2 evidence (the m-TS2R1-1 class, partially bound) and
a hatchless END-pin convention violation on the corrective itself
(re-aimed closed this lane); neither can lift the gate's verdict.

## Claim-by-claim disposition

* **sha256 executed against the committed log, not self-compared
  (m-TS2R1-1)** — VERIFIED. `r_ts2_r2_corr::sha256_of` runs
  `std::process::Command::new("sha256sum")` on
  `anchor_path(R1_SERIAL)` — resolved against the committed file at
  test time — and compares the output against the hardcoded literal
  `R1_SHA` (`5df06716f0435f6fdc2af1a44a1a6e904697c1bcc271393d32af494421bdfc7d`)
  AND against `sidecar_declared_sha(R1_SIDECAR)`, the first parseable
  64-hex `log_sha256=` row. Independently recomputed this review:
  `sha256sum tcg-smoke-2-r1.serial.log` == the literal == the sidecar
  row. A recomputed-vs-recomputed self-comparison would carry no
  literal — one is present.
* **The r1 log cannot be edited without the sha pin failing** —
  VERIFIED. Any byte edit moves the test-time digest: the
  `sha256_of(R1_SERIAL) == R1_SHA` assert fails regardless of sidecar
  state, so re-rolling the sidecar cannot mask it; and
  `declared == actual` catches a stale sidecar against an untouched
  log. `sha256sum` failing to run or the file being absent panics —
  fail-closed, not a silent pass. The re-derived defect pin in
  `r_rev_ts2_r1` recomputes the digest a second time independently.
* **`census:state_live_b_literal` counts non-UTF-8 correctly
  (n-TS2R1-1)** — VERIFIED. The walk reads `std::fs::read` (bytes) and matches
  `.windows(b"b\" state=live")` — `kernel/src/test.rs` is UTF-16LE
  (verified: `from_utf8` errors; `file` reports UTF-16 little-endian)
  and sits inside the walk's scope (`.rs`, outside `kernel/tests`,
  not under `.git`/`target`), so only the byte-wise read can scan it.
  Live recount this review == 1 (`shell/src/main.rs:658`
  `let live = b" state=live\r\n";`) == the central-table cell; the
  pin harness's own copies of the literal live under `kernel/tests`
  and are excluded by scope. Residual recorded as n-TS2R2-1.
* **dup-pid holds when a live row legitimately re-appears
  (n-TS2R1-2)** — VERIFIED. The pipeline is
  `grep -aoE '  pid [0-9]+ live [^[:space:]]+' | sort -u | awk '{print $2}' | sort | uniq -d`:
  `sort -u` on whole rows dedupes an identical re-printed table
  before pid extraction, so a re-asked `ps` stays legal — verified
  live through the script's own pipeline shape: `pid 8 live bye`
  twice → no dup; `pid 8 live bye` + `pid 8 live zed` → flags `8`;
  `pid 8 live bye` + `pid 9 live bye` → no dup (n-TS2R2-3 records
  that residual). The bound is conjuncted into
  `probe_ps_census_bounded`, surfaced as `ps_census_dup_pid=` in the
  sidecar failure block and the report line, and reaches the
  completion predicate. Residuals n-TS2R2-2/-3/-4.
* **Defect pin still discriminates on the pre-fix shape** — VERIFIED.
  The re-derived `defect_r1_serial_evidence_unpinned` conjuncts
  `read_anchor(`+`tcg-smoke-2-r1` in `r_tcg_smoke2_r1.rs`, a
  `log_sha256=` row in the r1 sidecar, and declared==recomputed —
  all absent on the `0ec1ac02` pre-merge tree (existence-only pin,
  no sidecar row). Running the tip-built pins with
  `R01A_HOST_REPO_ROOT` pointed at the `0ec1ac02` worktree:
  `defect_r1_serial_evidence_unpinned` and
  `nits_bound_at_current_truth` FAIL there (verbatim tails in the
  sidecar). On the merged tip they pass — the pins bind the repaired
  shape, not vacuously.

## Findings

* **m-TS2R2-1 (m) — re-aimed closed this lane.** The corrective's own
  END-reaching pins were hatchless: `r_ts2_r2_corr::lane_bookkeeping`
  asserted `mods.last() == "pub mod r_ts2_r2_corr;"` and
  `last_row.starts_with("| tcg-smoke-2-r2 |")` with no
  `successor_admits` hatch — against the convention the lane's own
  lib.rs decl block documents ("every prior END-reaching reader
  carries the successor_admits hatch"). Every prior lane's
  END-reaching reader carries it; this pair did not, so the next
  lane's landing false-failed both asserts. Re-aimed this lane
  (hatch added, `Re-aim (rev-tcg-smoke-2-r2)` marked) — the asserts
  still require the lane's entries admitted; not weakened.
* **m-TS2R2-2 (m).** The r2 serial log's sha binding is
  self-consistent only: `r2_serial_evidence_content_pinned` checks
  `sidecar log_sha256= == sha256sum(committed r2 log)` — but no pin
  binds the digest to a fixed literal (the r1 log gained `R1_SHA`;
  the lane's own r2 log did not). A re-rolled log+sidecar pair —
  regenerated or replaced evidence with a matching sidecar — passes
  every host pin. The content pin partially binds (five needle
  fragments must survive), so this is strictly weaker than
  m-TS2R1-1's existence-only pinning but remains the same
  evidence-integrity class re-opened on the corrective's own
  evidence. Fix shape: bind `R2_SHA`
  (`157c350edf73953e823fbdaeab9a77696524dce54da146450f3c3a784068c1d8`)
  as a literal in a pin file — defect pin
  `r_rev_ts2_r2::defect_r2_serial_sha_literal_bound` expected-red.
* **n-TS2R2-1 (n).** The tree-wide census needle is the exact literal
  `b" state=live`: a producer shaped `" state=live"` (str literal
  passed through `as_bytes()`), `b"state=live"` with the leading
  space emitted separately, a raw byte-string (`br#"…"#`), assembled
  fragments, or a non-.rs source (`.S` asm, `include_bytes!`/`include_str!`
  payloads, text in a non-ASCII-compatible encoding inside an .rs)
  evades the count. The dir-prune `contains("/.git")` also skips
  `.github/`; the file filter is `.rs`-only. Strictly stronger than
  the SHELL-scoped count it replaced — but a literal-shape census,
  not a semantic sole-producer bound.
* **n-TS2R2-2 (n).** The dup-pid bound is a union across prints:
  `sort -u` dedupes identical lines log-wide, so a pid *recycled*
  between two successive `ps` prints (probe retry after a seeded
  domain exits and its pid is reused under another seeded name —
  e.g. `  pid 8 live bye` then `  pid 8 live bootcheck`) flags a
  false `ps_census_dup_pid=`. Narrow: needs ≥2 prints plus reuse; a
  per-print check would be tighter.
* **n-TS2R2-3 (n).** The bound is pid-direction only: a domain
  listed live twice under DISTINCT pids (`  pid 8 live registry` +
  `  pid 9 live registry`) passes both bounds — the name-set bound
  dedupes `registry` and no pid repeats. The "domain recorded live
  twice" case the lane documents is only caught when the pid
  collides; a name-duplication bound would catch it.
* **n-TS2R2-4 (n).** `sidecar_declared_sha` binds the FIRST
  parseable `log_sha256=` row only — a second conflicting digest row
  appended later in the same sidecar is unverified. Currently one
  row per sidecar (count pinned).

## Pins (kernel/tests/r01a-host/src/r_rev_ts2_r2.rs)

  sound_sha_binds_committed_log
  sound_census_bytewise_treewide
  sound_dup_pid_distinct_rows
  sound_defect_pins_discriminate_prefix
  reaim_corr_end_pins_carry_successor_hatch
  defect_r2_serial_sha_literal_bound   (expected-red until a corr lands)
  nits_bound_at_current_truth
  lane_bookkeeping
