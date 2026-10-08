# REVIEW -- w25-fchmodat2 (rev-w25-fchmodat2)

Hostile independent review of the merged `feat/w25-fchmodat2`
lane: merge `cefc5ce29` ("merge feat/w25-fchmodat2 into
wave1/integration (chronological union; healed dedup damage
in linux_leg grafts cs/hs)", Merge: `af1ce624a` +
`dada58693`; merge-base `460aa7232a`; lane tip `dada58693`).
Reviewed tree: `rev/w25-fchmodat2` cut at the merge tip
itself. Every claim below was re-derived from committed
bytes and fresh builds/runs -- none of the lane's recorded
numbers were trusted.

**VERDICT: REVISE -- 1C/0M/1m/0nn.** The wire is honest
(40/40 singleton `w25f2` marks all `ok=1`, the `cnt` ledger
`fa=28 lg=2 ch=3` matches this review's independent strace
door tally door-for-door, `w25f2 done:` :119643 strictly
after `w25rs done:` :119642, zero `w25f2 fail`/ok=0), the
lane-tip and lane-base ELF numbers reproduce BYTE-EXACT
(BASELINE `9391fc60..` 191 PT_LOAD / GRAFTED `3f1684fb..`
192), the claimed linux_leg.rs heal is real (all three
grafts byte-identical to their owning lane tips), the
merged-tip demand 211 holds the armed 3840..4096 band,
pack determinism holds (cpio `1c9a2b11..` / init
`9d6255f9..` byte-exact on rerun), every host verdict
reproduces on this review's own probes, impl pins 8/8
green on the merged tip, abi-freeze PASS, zero production
bytes, firstness verified. What fails: (a) the merged tip
does not compile -- raw unresolved diff3 markers were
committed inside `init/src/loader.rs` (born in this
merge, clean on both parents); (b) the pin suite is
marker-blind -- `stage_span_held` stays green on an
uncompilable needled file.

## Re-derived TRUE (the lane's substantive claims all hold)

- **Merge identity.** `cefc5ce29` is a two-parent merge of
  `af1ce624a` (P1, the integration tip carrying the
  union-resolver dedup damage in linux_leg.rs) and
  `dada58693` (lane tip). Merge-base `460aa7232a`. The
  fchmodat2 lane forked BEFORE cachestat/map-shadow-stack
  landed, so the lane tip carries only its own graft; the
  merge restored cs/hs + added f2.
- **linux_leg.rs heal VERIFIED (but see F-1).** On the
  merged tree: `W25CS_CTRS` @:15281, `W25HS_CTRS` @:15314,
  `W25F2_CTRS` @:15339; arm calls @21835-21837 +
  @29238-29240 at both uart sites; done prints ordered
  `w25rs` @33450 < `w25cs` @33465 < `w25hs` @33488 <
  `w25f2` @33500. Each graft region byte-compared against
  its owning lane tip: identical, including the `[vmm_smoke]`
  prefix + `\n` prints the P1 damage had dropped. Evidence:
  `kernel/logs/rev-w25-fchmodat2/heal-verify.txt`.
- **P1 damage confirmed.** `af1ce624a` does not compile
  `vmm_smoke` (`cargo check` -> "this file contains an
  unclosed delimiter"): cs_arm -1 brace, hs_arm -3 braces +
  prints. The heal restored them -- and introduced a new
  break in loader.rs (F-1).
- **Carrier wire, recomputed.** Committed
  `carrier-release.host-smp1-m768.log`, 119,655 lines: all
  40 `w25f2` stage marks exactly once with `ok=1` (ini ->
  gpd -> msk/mnt/dmd/fcr -> apl/avf -> dfd/dvf ->
  ndf/bad/abs -> f10/f20/f40/f1k -> slf/sfl/sfv/snf ->
  chn/cfw/cfv -> dng/dnf -> emp/epf/epv -> eno/nul/dot/prm
  -> lgc/lgv -> rom -> cld -> cnt -> all/all+); `w25f2
  done:` :119643 strictly after `w25rs done:` :119642,
  census echo all=1 per stage + fa=28 lg=2 ch=3; terminal
  `teardown via SYS_PROCESS_EXIT` last line; zero
  `w25f2 fail`, zero `ok=0`. Evidence:
  `kernel/logs/rev-w25-fchmodat2/carrier-recount.txt`.
- **Ledger vs strace, independent tally.** The committed
  `dry-run.strace` (envelope `timeout 15 unshare --fork
  --pid --mount-proc /tmp/w25f2-initdry`) recounts to the
  same ledger: `syscall_0x1c4` x32 = 28 parent fa2-wrapper
  calls + 4 child-direct calls; `fchmodat(` x2 = lg door;
  `fork()` x3 = ch door. Door-usage ledger honest.
- **FOUR-way FEATURED union ELF rebuild** (verbatim
  RUSTFLAGS `-Tagent.ld` recipe, `--features
  w22-virtio-console`, per-tree isolated CARGO_TARGET_DIR):
  lane base `460aa7232a` sha256
  `9391fc604c3e774a433ad9fbb59d52c6193324355ec33a47d969b7dbf4361fb5`
  191 PT_LOAD (162+18+11) demand 210 == recorded BASELINE
  byte-exact; lane tip `dada58693` sha256
  `3f1684fb789ef40e3466c3b3808e7842fa722acbb3b8752d64a37c5f50c399d7`
  192 PT_LOAD (162+18+12) demand 211 == recorded GRAFTED
  byte-exact; merge parent `af1ce624a` DOES NOT COMPILE
  (unclosed delimiter, no ELF exists); MERGED TIP
  `cefc5ce29` sha256
  `8f7cfa44d605aaf7dbf13d5a0d94d462290bfbdb23d49d9719d5bbf646f8b2ac`
  192 PT_LOAD (162+18+12) = demand 211 -> armed
  3840..4096 (256 slots) HELD with +45 headroom. The merged
  sha differs from the lane-tip sha honestly (the healed
  cs/hs grafts add bytes the lane tip lacked); the page
  count is identical. Evidence:
  `kernel/logs/rev-w25-fchmodat2/elf-remeasure-4way.txt`.
- **Host re-probe, own code.** Two fresh probes written
  for this review (`host-reprobe.c` libc syscall(2) probe,
  `host-reprobe-priv.c` boxed legs; NO lane code, different
  shape from the persona's asm init): every claimed verdict
  reproduced -- bas rc=0 + mode applied; five illegal flag
  bits all -EINVAL(-22) AND EINVAL precedes the walk
  (missing path + bad flag still -EINVAL, flags=0 missing
  -> -ENOENT); link taxonomy: follow chmods the target
  (targ 0600->0640, lnk stays lstat 0777), NOFOLLOW ->
  -EOPNOTSUPP(-95) on live link AND dangling, dangling
  follow -> -ENOENT; fd grammar -ENOTDIR/-EBADF/-EFAULT;
  fd+""+AT_EMPTY_PATH chmods the fd's inode (0601 applied);
  "" without EMPTY -> -ENOENT; legacy nr 268 called with a
  stuffed r10 junk flag -> ignored, chmods the target
  through the link (the dishonest contract, verified);
  procfs magic link NOFOLLOW -> -EOPNOTSUPP; owned file on
  a remount-ro tmpfs (private mountns) -> -EROFS(-30);
  setuid(65534) child on root-owned file -> -EPERM
  (errno 1, NOT EACCES -13 -- the lane's correction over
  the handoff's -13 verified); AT_FDCWD+""+EMPTY_PATH
  chmods the CALLER'S CWD INODE (boxed child parked in a
  sacrificial dir, cwd -> 0600; the box-killer discipline
  held -- /tmp stays 1777, $HOME stays 750);
  AT_FDCWD+"."+EMPTY -> CWD -> 0640. Evidence:
  `kernel/logs/rev-w25-fchmodat2/host-reprobe.{c,log}` +
  `host-reprobe-priv.c`.
- **Pack determinism + persona.** Rerun produces cpio
  sha256 `1c9a2b11..a34` byte-exact twice; init sha256
  `9d6255f9..348` byte-exact vs sidecar; gcc rc=0 ambient
  warnings only.
- **Scope.** Merge delta touches only lane surfaces +
  linux_leg.rs heal + loader.rs clause + TRACK-U/lib.rs/
  .gitignore: zero kernel/src + shared + libveridian + pm
  bytes vs both P1 and base `460aa7232a`. US-ASCII clean on
  every authored surface (the non-ASCII em-dash bytes in
  linux_leg.rs/loader.rs are ambient pre-existing comment
  content, 418 on both parents -> 416 merged -- none
  introduced by this merge). rustfmt clean on the impl pin.
  Firstness: zero fchmodat2 call-sites in
  tools/linux-guest/src, vmm_smoke/src,
  kernel/tests/r01a-host/src outside the lane's files.
  Evidence: `kernel/logs/rev-w25-fchmodat2/scope-audit.txt`.
- **Impl pins on the merged tip.** `r_w25_fchmodat2` 8/8
  green (the pinned content survives intact -- including
  inside the conflict markers, see F-2). abi-freeze PASS
  (74 transitions amendment-covered; one ambient
  evidence-resolution FAIL mid-stream is pre-existing and
  covered by later markers -- recorded, not this lane's).

## Findings

### F-W25F2-REV-1 (C) -- merged tip does not compile: unresolved diff3 markers in init/src/loader.rs

`init/src/loader.rs` :2837-2843 on `cefc5ce29` carries
committed conflict markers verbatim:

```
            base: 3840,
<<<<<<< HEAD
            limit: 4096, // Re-aim (union w25-mount-fs + ...
||||||| 460aa7232
            limit: 4096, // Re-aim (union w25-mount-fs + ...
=======
            limit: 4096, // Re-aim (union w25-mount-fs + ...
>>>>>>> origin/feat/w25-fchmodat2
        },
```

Both sides are the same `limit: 4096,` value -- only the
accumulated `// Re-aim` provenance comment differs (HEAD's
union chain vs the lane's appended clause). The union
resolver could not pick and shipped the diff3 text raw.

**Provenance: born in this merge.** `git show
af1ce624a:init/src/loader.rs`, `dada58693:...`, and
`460aa7232a:...` all carry zero marker lines. The marker
sweep across the merged tree (`^<<<<<<< | ^======= |
^>>>>>>> | ^|||||||` on every tracked text file) hits only
this file. Compile verdict on the merged tip: `cargo
+nightly-2026-09-02 check -p init` -> hard error ("conflict
markers indicate that a merge was started but could not be
completed"), `init` bin fails to compile.

**Escape analysis (why no gate caught it):** the r01a-host
pin suite is host-side text matching; `cargo check -p
vmm_smoke` does not build the init crate; abi-freeze
compares manifest text; and the lane's `stage_span_held`
pin greps for `limit: 4096` which remains present INSIDE
the markers (F-2). Same failure class the disclosed P1
dedup damage caused in linux_leg.rs -- the union resolver's
unresolved regions ship verbatim. Evidence:
`kernel/logs/rev-w25-fchmodat2/merge-marker-evidence.txt`.

**Heal:** resolve the block to the unioned comment (or one
side's comment) with zero marker lines; `cargo check -p
init` green. The defect pin `defect_F_w25f2_rev1_
loader_diff3_markers` asserts marker absence and is
expected-red until then.

### F-W25F2-REV-2 (m) -- pin marker-blindness

`r_w25_fchmodat2.rs`'s `stage_span_held` (and the
bookkeeping class generally) asserts needle-presence only:
`"limit: 4096"`, `"Re-aim (w25-fchmodat2, FEATURED
re-measure)"`, `"3840.."` all remain present inside the
conflict block, so the suite reports 8/8 green on a tip
whose pinned file cannot compile. Heal: a stray-marker
guard (`^<<<<<<<`/`^=======`/`^>>>>>>>`/`^|||||||` absence
on the touched .rs files) added to the lane's bookkeeping
pin -- the defect pin `defect_F_w25f2_rev2_
pin_marker_blindness` asserts its presence, expected-red.

## Residuals (verified, not defects)

- P1 `af1ce624a` itself is uncompilable in vmm_smoke (the
  pre-existing dedup damage this merge healed) -- context
  for F-1, not a defect of this merge.
- abi-freeze mid-stream `FAIL (regen provenance @
  240cc1078e09): amendment marker cites evidence that does
  not resolve` -- ambient, pre-dates this merge, covered by
  later markers; final verdict PASS.
- The `cnt` ledger counts door usage (fa=28 wrapper calls)
  not raw syscall count (32) -- honest, narrated.
- The two `>>>>>>>`-looking lines elsewhere in the tree are
  a quoted evidence line in `rev-w25-pkeys.cmd.txt` and a
  binary fuzz-corpus blob -- ambient.

## Review lane bookkeeping

- Pins: `kernel/tests/r01a-host/src/r_rev_w25_fchmodat2.rs`
  (re-derivations + 2 expected-red defect pins; 10 tests).
- Evidence: `kernel/logs/rev-w25-fchmodat2/`
  (elf-remeasure-4way.txt, merge-marker-evidence.txt,
  heal-verify.txt, carrier-recount.txt, scope-audit.txt,
  host-reprobe.{c,log}, host-reprobe-priv.c, paired suite
  tails when landed).
- Sidecar: `kernel/logs/solo-integration/rev-w25-fchmodat2.cmd.txt`.
- TRACK-U row `| w25-fchmodat2-rev |` (pair-adjacent);
  lib.rs x3 admits (sorted MODS after `r_rev_w25_fanotify`,
  pair-adjacent ROWS after `| w25-fchmodat2 |`, END decl);
  `.gitignore` +2 negations for the rev evidence dir.
- Zero kernel/src + shared + libveridian + pm + vmm_smoke +
  init/src + tools bytes (REVIEW ONLY).

## Corrective addendum (corr-w25-fchmodat2)

The corr lane closed the findings; pin
`kernel/tests/r01a-host/src/r_corr_w25_fchmodat2.rs` asserts
the FIXED states live, corr doc
`docs/tracku/CORR_W25_FCHMODAT2.md`, evidence
`kernel/logs/corr-w25-fchmodat2/`.

- F-W25F2-REV-1 (C): CLOSED integrator-side (verified) --
  the heal commit `63e8ef7ba` (inside the rev-cachestat
  merge) folded the unresolved diff3 block out of
  `init/src/loader.rs` chronologically and appended the f2
  clause at the end of the loader clause chain. On the corr
  lane's base `dbf9a2e00`: zero `^<<<<<<<`/`^=======`/
  `^>>>>>>>`/`^|||||||` lines in loader.rs and `cargo check
  -p init` finishes green (2 dead-code warnings only) --
  transcript `kernel/logs/corr-w25-fchmodat2/init-check.txt`.
  The corr lane touched zero init/src bytes.
- F-W25F2-REV-2 (m): CLOSED -- `stage_span_held` in
  `kernel/tests/r01a-host/src/r_w25_fchmodat2.rs` now scans
  every .rs file the lane touched (init/src/loader.rs,
  vmm_smoke/src/linux_leg.rs, kernel/tests/r01a-host/src/
  lib.rs, the pin file itself) for `^<<<<<<<`/`^=======`/
  `^>>>>>>>`/`^|||||||` lines BEFORE trusting the presence
  needles, so the pin can no longer sit green on a needled
  file parked inside unresolved conflict markers. The guard
  text carries the marker literals this pin's defect
  assertion requires; `kernel/logs/corr-w25-fchmodat2/
  marker-scan.txt` records the functional re-derivation
  (zero marker lines on all four files at head).

Defect pins: `defect_F_w25f2_rev1_loader_diff3_markers` is
green at base AND head (integrator-healed, never red on this
lane's window); `defect_F_w25f2_rev2_pin_marker_blindness`
flips green at head on the healed impl pin.
