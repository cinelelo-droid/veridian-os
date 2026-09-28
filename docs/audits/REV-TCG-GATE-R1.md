# REV-TCG-GATE-R1 — hostile re-review of corr/tcg-gate-r1

Date: 2026-09-28. Branch `rev/tcg-gate-r1-1` off
`hoplite/parion-f1e092d0` tip `e0ee18dd`-merge `cfcfe7ba` (the reviewed
work is merged: `corr/tcg-gate-r1` commit `e0ee18dd`, merge `cfcfe7ba`;
report of record `docs/tracku/TCG-GATE.md`, gate
`tools/check-boot-smoke.sh`, pins `r_tcg_gate_r1.rs` + re-aimed
`r_rev_tcg_gate.rs`/`r_tcg_gate.rs`). Review lane — read-only on
production files: findings filed, no code fixed (pin module + this
report + ledger row + sidecar only). Commit style
`rev/tcg-gate-r1-1: ×N`; pins module `r_rev_tcg_gate_r1`
(`kernel/tests/r01a-host/src/r_rev_tcg_gate_r1.rs`).

Under review: the corrective for REV-TCG-GATE's `0c/1M/3m/7n` —
anchored sole-line `vfs:`/`tmpfs:` namespace markers, bounded probe
re-injection (30s inside 300s), `rx_silent` gated on zero
post-injection growth, scoped `exception_hit` + lowercase
`This is fatal`, `-vga none`→`-display none` layout fix, and
`|`-fragment encoding of multi-print spawn markers.

Verdict: **SOUND — `0c/0M/2m/3n`**. Every closed finding verifies at
mechanism level and every fix pin fails on the pre-fix script
(`e0ee18dd^` — needle census reproduced). The corrective also found
and fixed two NEW gate artifacts live (`-vga none` slot shift,
marker splice) with verbatim sidecar evidence. Two minors and three
nits follow; none is a false-pass vector on the default profile.

## Method

Read `tools/check-boot-smoke.sh` (pre- and post-fix via
`e0ee18dd^`:`e0ee18dd`), `docs/tracku/TCG-GATE.md`,
`docs/audits/REV-TCG-GATE.md`, `r_tcg_gate_r1.rs`, `r_rev_tcg_gate.rs`,
`r_tcg_gate.rs`, the corr sidecar
(`kernel/logs/solo-integration/tcg-gate-r1.cmd.txt`, 3 live runs), and
re-verified every asserted shape against the emitting source
(`shell/src/main.rs` cmd_ls/con_write/refuse_line/fs_ls + the
CONSOLE_CHUNK_BYTES=48 chunking contract, `init/src/loader.rs`
spawn_driver_domain + DRIVER_DOMAINS `record_id: 0x1800`,
`kernel/src/arch/x86_64/interrupts.rs` handler dispositions,
`kernel/src/serial.rs` claim/emergency paths, `kernel/src/main.rs`
int3 self-test, `tools/run-userland-tcg.sh` layout + forbidden list),
plus a live gate run on this lane (`--keep`; tail in sidecar).

## Verified sound

- **(1) Anchored markers cannot be satisfied by any refusal/error
  line.** `cmd_ls` emits the tag and the colon in *separate* door
  calls — success arm `con_write(tag)` + `con_write(":\r\n")`,
  refusal `con_write(tag)` + `refuse_line(": not registered")`
  (`shell/src/main.rs:1400-1416`). For `^vfs:[[:space:]]*$` to fire on
  a refusal, a foreign `\r\n` would have to land *inside* the
  `: not registered` write — impossible: it is 17 bytes, under
  `CONSOLE_CHUNK_BYTES=48`, so it is one door WRITE (atomic at the
  console's per-request service granularity). An interleave *between*
  door calls yields `vfs<garbage>` or `vfs\r\n` — no colon →
  fail-closed. Partial-write shapes likewise only ever drop the
  colon. Verified live: corr run 2 shows `vfs:`/`tmpfs:` as sole
  header lines over a real D1 listing.
- **(2) Retry/backoff cannot hang past declared timeouts.**
  `probe_next` advances by `TCG_SMOKE_PROBE_RETRY` per firing and the
  arm requires `now < probe_deadline`; the deadline check runs every
  poll iteration (~2s cadence) and `kill_qemu` teardown is bounded
  (10×0.5s TERM grace → KILL). Every blocking primitive inside the
  loop is bounded: FIFO writes ride the held `O_RDWR` fd (self-reader,
  never EPIPE; ~200B total injected vs 64KiB pipe buffer — cannot
  stall), greps are over a serial-rate-bounded log, `wait` follows
  SIGKILL. `probes_sent` still arms exactly once; `TCG_*=0` degenerate
  values fail or fast-fail cleanly.
- **(3) exception_hit scoping holds — including the single-#BP
  hiding question.** Ground truth in interrupts.rs: kernel-context
  #BP is *print+return, non-fatal*, and the self-test int3
  (`main.rs:1561-1564`) is unconditional — no feature gate. Therefore
  any real kernel #BP *adds* a second `[EXCEPTION] #BP` line →
  `bp_count > 1` trips; a real crash cannot hide in the single
  allowance because hiding requires the self-test to not fire, which
  means boot died before Phase 6 and the ordered spine fails anyway.
  Non-#BP vectors (#DE/#GP/#PF/…) all flag via the negative grep;
  `This is fatal` covers the lowercase #DE prose. Ring-3 faults print
  `[USERFAULT]`, never `[EXCEPTION]` — user faults can't feed the
  #BP count (deliberate: a faulted domain parks and starves its
  markers → fail-closed).
- **(4) `|` cannot appear legitimately in boot text and break
  anchoring.** `|` lives only in marker syntax (`local IFS='|'`);
  log text is matched per-fragment with `grep -F`. The three spawn-
  marker fragments map 1:1 to `spawn_driver_domain`'s three `print()`
  calls (loader.rs:2960-2962). A literal `|` inside a *marker* would
  mis-split, but none exists — checked.
- **(5) `-display none` is verified correct for today's layout.**
  corr run 2 wire evidence: VGA@00:01.0, e1000@00:02.0,
  virtio-blk@00:03.0 → record 0x1800 resolves, blk spawned, D1
  mounted, `hello.txt` read over real virtio-blk. Parity with
  run-userland-tcg.sh confirmed (no `-vga` there either).
  *Robustness caveat → m-R1-1.*
- **(6) Defect pins fail on the pre-fix script.** Needle census at
  `e0ee18dd^`: `PROBE_LS_MARKER="vfs:"` present (new:
  `PROBE_LS_MARKERS`/`probe_ls_answered`/`probe_retry_s`/
  `probe_next`/`exception_hit`/`This is fatal`/`kill -9`/
  `dma-translation`/`porcelain`/`TREE:`/`FLAGS:`/`=~ ^[0-9]`/
  `marker_span`/`IFS='|'` all absent), `-vga none` present. Every
  new-shape assertion in `r_tcg_gate_r1.rs` + the re-aimed
  `r_rev_tcg_gate.rs` defect pins is unsatisfiable on the old script.
- **(7) Doc/nit dispositions are honest.** TCG-GATE.md carries the
  retry semantics, the rx_silent/unmatched split, the scoped
  exception rule + why bare `[EXCEPTION]` is banned, the
  dma-translation probe parity, TREE/FLAGS provenance, the
  unreachable-unclaimed disclosure (n-TG-5), the residual
  non-numeric-only HARNESS-FAIL bound (n-TG-6), and the pm-never-
  registers residual with a concrete follow-up (unclaimed profile /
  gdb held-ring). The sidecar records three verbatim live runs
  incl. the 900s-window pm-absent run classified correctly as
  `probe_answers_unmatched`.

## Findings

### m-R1-1 (minor) — the slot fix reproduces the layout but does not pin it

`-display none` is correct *today*, but the fix encodes the same
implicit auto-assign dependency that caused the defect: the
virtio-blk device carries **no `addr=`**, so its 00:03.0 slot is an
emergent property of (VGA present) + (default e1000 NIC) + (command-
line `-device` order). Any later `-device` inserted before
virtio-blk, a `-nic none` (removing e1000@00:02.0), or a QEMU
default-device change silently re-shifts the slot →
`spawn denied` → the same misdiagnosed-wedge shape this lane just
burned a run on. The pin (`fix_qemu_device_layout_matches_spec_bdfs`)
forbids the literal `-vga none` string only — it cannot see other
layout-mutating args. run-userland-tcg.sh has the same unpinned
assumption (it *does* at least grep the wire for
`[PCI] device bdf=0000:00:03.0`, which the gate does not).

Fix direction (either): pass `addr=0x3` on the virtio-blk-pci device
(explicit, immune to auto-assign drift; keep in sync with the runner),
or assert the PCI-enum marker `[PCI] device bdf=0000:00:03.0`
pre-claim (it is SYS_PRINT but precedes the claim bind — already on
the wire) so a slot shift fails with a named cause instead of probe
starvation. Fail direction today is still closed (BOOT-FAIL), hence
minor.

### m-R1-2 (minor) — spawn markers prove attempt, not success; no `spawn denied` forbidden token

`print("[loader] Spawning driver domain '")` + `print(spec.elf_name)`
+ `print("'...\n")` run at `spawn_driver_domain` *entry*
(loader.rs:2960-2962), before every resolution/denial check — a
denied spawn satisfies the spine marker verbatim. Observed live on
corr run 1: the marker printed *and* `[loader] request does not
resolve against inventory; spawn denied` printed, in the same boot.
The sibling evidence runner forbids `spawn denied`, `spawn deferred`,
and `claim failed` outright (run-userland-tcg.sh:927); the gate's
FORBIDDEN_PATTERNS omits all three. Today every denial is caught
transitively (blk→vfs/pm probe starvation, console/shell/tmpfs→UART
markers, pm→PM_CHAIN in unclaimed mode), so this is a directness and
diagnostic-quality gap, not a false-pass — but on a future profile
where a denied domain has no downstream marker, the spine reads
satisfied while the domain never ran.

Fix direction: add `spawn denied` (and ideally `spawn deferred`,
`claim failed` — runner parity) to the forbidden set; on the default
profile no denial is legitimate, so the token is free.

### n-R1-1 (nit) — exception_hit also flags *non-fatal* kernel exceptions

#DB, NMI, #OF are kernel-context print+return dispositions like #BP
(interrupts.rs:65-104), so the scoped rule forbids events the kernel
deliberately survives — e.g. a stray NMI or a `into`-less #OF is
BOOT-FAIL. Over-detection is the correct bias for a gate, but
TCG-GATE.md's "halting exception handlers print `[EXCEPTION]`"
framing overclaims — several covered vectors do not halt. Post-claim
exception prints are SYS_PRINT-diverted, so the rule's window is
pre-claim only (the same disclosed blind spot, worth one line); a
spliced `[EXCE…PTION]` token escapes the scoped rule exactly as it
escapes any line-scan — fail-closed via marker starvation.

### n-R1-2 (nit) — fragment matching can composite a marker across distinct events

`marker_span` requires fragments at non-decreasing line numbers but
never requires they come from the same line/event. frag1
(`[loader] Spawning driver domain '`) and frag3 (`'...`) are shared
by *every* spawn line; only frag2 (the elf name) is domain-specific —
and elf names print in other contexts (`[init-choreo] <elf> bundle
installed`, `anchor move failed for <elf>`). A spawn line that never
printed could composite-match from a sibling's spawn line + a later
elf-name mention + another `'...`. Requires a spawn skipped *and* the
name printed later — contrived today (every DRIVER_DOMAINS entry is
attempted in sweep order, denials don't name the elf); flagged so the
relaxation is recorded, not because it fires. Fix direction if it
ever matters: bound the span (`last_line - first_line <= N`) or make
frag1 domain-unique.

### n-R1-3 (nit) — unquoted fragment expansion still glob-matches

`for frag in $marker` under `local IFS='|'` also applies pathname
expansion: fragments contain `[...]` bracket patterns (`[loader]`,
`[init]`, …); a matching filename in the working directory would
rewrite a fragment (fail-closed — marker missing — but a confusing
flake). `set -f` or an explicit split would nail it down. Also noted
in passing: `probe_ls_answered` proves `fs_open` succeeded — a
registered vfs whose LIST then errors (`fs_arm_err` prints, no
forbidden token) still satisfies the header; asserting a dirent row
or `bytes type=` under the header would strengthen it. Both
cosmetic.

## Residual (carried, not a finding against this lane)

pm never registered inside the full 900s extended window while every
sibling registered in ~2min — TCG-depth vs post-claim wedge remains
inseparable on the wire by design (pm's prints sit in the held ring).
TCG-GATE.md flags it for a follow-up lane (unclaimed-profile boot or
gdb/held-ring read). The gate's `probe_answers_unmatched` BOOT-FAIL
classification is honest either way.

## Pins

`kernel/tests/r01a-host/src/r_rev_tcg_gate_r1.rs` binds both halves:
sound pins hold the verified machinery (anchored marker ↔ cmd_ls
emission order + chunk bound, bounded retry window, zero-growth
rx_silent gate, scoped exception rule + unconditional self-test +
print-return #BP, `-display none`-only layout + 0x1800 record parity,
OPTIONAL-unwired status), and defect pins bind the open findings at
current truth (no `addr=` on the virtio-blk device, spawn marker at
entry-before-denial + `spawn denied` absent from FORBIDDEN_PATTERNS,
non-decreasing-only fragment ordering, non-fatal exceptions in the
forbidden class) so a corrective must edit them out. Plus
deliverables/bookkeeping.
