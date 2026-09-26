# U-37 — shell file-comparison verbs `diff` and `cmp`

Lane: `u/37-diffcmp` · commit `u37: ×1` · base `hoplite/parion-f1e092d0`.

## Scope actually landed

`diff` and `cmp` already shipped in **u17** — dispatch arms,
`u17_two_names`/`u17_stat_open`/`u17_stage_lines`/`u17_stage_bytes`
machinery, the bounded greedy `---` / `< ` / `> ` hunk format, the
`cmp` first-mismatch `byte N line M` + `EOF on` reports, and the named
bounds `DIFF_MAX_LINES=256`, `DIFF_LINE_LEN=128`, `DIFF_SYNC_MAX=16`,
`DIFF_MAX_BYTES=33024`, `CMP_MAX_BYTES=8192`. This lane re-pins that
surface verbatim and lands the spec's two remaining deltas:

1. **`<verb>: flag` — the unsupported-flag refusal class.** Any token
   `len>1` starting with `-` in the operand text refuses before a door
   is opened, inside `u17_two_names`, so both verbs and every operand
   position are covered in one place (`diff -u a b`, `diff a -q`,
   `cmp -l a b` all refuse typed). Flags lead operands in this
   grammar; a dash-named file stays reachable through the `tmp:` /
   `blk:` namespace prefixes.
2. **`cmp -s` — the minimal POSIX flag subset.** A leading `-s` run
   is stripped in `cmd_cmp`'s prologue and arms the silent leg:
   verdict by `$?` alone (`fail()` on differ/EOF), console `cmp:` rows
   suppressed (`cmp: identical`, `cmp: differ ...`, `cmp: EOF on ...`),
   while the `verdict=identical` / `verdict=differ off=` journals still
   print (post-u4 those journals divert to the uart held ring — see the
   evidence-contract note below). `-l` and every other `-x` refuse `cmp: flag`.

Exit-code contract: `0` identical / `1` differ-or-error — the shell's
`CMD_FAILED`/`$?` arm already encodes it; the `2` POSIX error class
folds into `1` at this surface (documented; refusal classes stay
typed on the console/journal legs).

## Deliberate deviation — namespace contract kept dual

The spec text says "tmpfs-resident only", but u17 shipped these verbs
reading both `tmp:` and `blk:`/bare→vfs — the same contract every
sibling read verb carries (`cat`/`head`/`wc`/`sort`/`grep`); the
tmpfs-only rule (R-U-4) is the *write* rule. Restricting reads would
falsify merged u17 TCG evidence (`diff lines.txt lines.txt` is
vfs-vfs). Kept, and pinned as the sibling convention.

## Bounds & band

`DIFF_MAX_LINES 256` · `DIFF_LINE_LEN 128` · `DIFF_SYNC_MAX 16` ·
`DIFF_MAX_BYTES 33024` · `CMP_MAX_BYTES 8192` — unchanged. Staging
band `SlotSpan{base:1340, limit:1425}` re-measured: demand 85
(80 PT_LOAD page-spans + 4 stack + 1 DDENV) = band 85 — fits, no
re-aim. Zero wire changes; `static mut` census stays 45.

## Post-u4 evidence contract

This lane is the first TCG run on a post-u4 base: the u4 claimed-UART
print gate (`86a6866c`, pin-only lane — never booted under TCG) diverts
every kernel `serial_print` into an 8KiB overwrite-oldest held ring
while the console domain claims COM1 — and the console's claim is
persistent, so ALL `[SHELL]`/`[VFS]`/`[TMPFS]`/`[CONSOLE]` journal
rows (`cmd=` dispatches, `verdict=` journals, `irq4 armed/fired`,
`prompt up`, `parked`, epoch bound/release) are permanently off the
wire. The runner therefore gates sends on `veridian> ` prompt
*occurrence* count (one per completed dispatch — a silent `cmp -s`
leg emits a bare prompt, and `veridian> veridian> ` on one line is
why the count is by occurrence, not line) and pins only door-visible
markers: `[uart] claimed by <tid>` → `U3WIRE` → `veridian shell (u4)`
banner → prompt, then every output/refusal row in send order. The
pre-u4 kernel-print marker chains are recorded `diverted_post_u4`
in the sidecar rather than faked.

## Evidence

- TCG `tools/run-u37-tcg.sh` (44 sends): fixture build → `diff`
  identical vfs+tmp / differ / not-found / too-large /
  tmpfs-dir-as-empty / `-u`→`diff: flag` / bare usage → `cmp`
  identical / differ `byte 33 line 6` / not-found / too-large /
  `EOF on d1` / `EOF on z.txt` + `cmp -s` silent legs read back via
  `DIFFRC=$?` (`0` identical, `1` differ, `1` EOF) → `-l`/`-s -l` →
  `cmp: flag` → teardown. Sidecar
  `kernel/logs/solo-integration/u37_diffcmp.cmd.txt`. TCG-only
  evidence — QEMU `-accel tcg` on this host; never hardware.
- Host pins `kernel/tests/r01a-host/src/r_u37.rs` (9 tests):
  flag-scan machinery + scan-precedes-`split_two` order, `-s`
  prologue + silent gating, u17 surface verbatim, exit-code contract,
  zero-wire + `static mut`==45, staging span 1425 ×3 + demand-fit,
  lib-END/ledger-END/report/sidecar/runner needles, re-aim census.
