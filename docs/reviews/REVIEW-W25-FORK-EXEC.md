# REVIEW: w25-fork-exec -- hostile independent re-derivation

Lane `rev-w25-fork-exec` (branch `rev/w25-fork-exec`).
Subject: `w25-fork-exec` merged on `wave1/integration` at
`b202c7d21` (merge parents `de260a897`/`772576788`). Doc
`docs/tracku/W25_FORK_EXEC.md`; evidence under
`kernel/logs/w25-fork-exec/` -- canonical
`carrier-release.host-smp1-m768.log` (sha256
`d8f2447b01a1ecca6a4866604a3e5e4e9550efee8b2bf56c2926b17c13eed910`,
86,705 lines; matches the committed `.cmd.txt`
`iter1_log_sha256`, `iter1_terminal_marker=observed`,
`exit_status=0`, `marker_misses=0`). Impl pin
`kernel/tests/r01a-host/src/r_w25_fork_exec.rs` (7 tests).
Impl production delta (merge first-parent diff
`de260a897..b202c7d21`): `init/src/loader.rs` (stage_span
re-aim only), `vmm_smoke/src/linux_leg.rs` (census counters +
arms + print), `tools/linux-guest/pack-w25-forkexec-initramfs.sh`,
`tools/linux-guest/src/w25-fx-child.c`,
`tools/linux-guest/src/w25-fx-init.c` -- exactly five files,
zero `kernel/src`/`shared` bytes, as claimed.

Basis: independent re-derivation from the committed log bytes,
the merged `vmm_smoke`/persona sources, and live ELF
re-measurement. Every logged line quoted here was extracted
verbatim from the committed carrier; every field was reparsed
from the marker text and every claimed line number was checked
against the committed bytes, not trusted from the doc.

## VERDICT: REVISE -- 0 critical / 0 major / 1 minor / 4 notes

Every mechanism claim re-derives byte-exact from the committed
carrier: the fork/execve/waitpid chain ran as REAL guest
syscalls on a real Linux kernel, the exit-status decode is
honest waitpid arithmetic, the pid is continuous across the
exec boundary, the COW separation excludes shared write-back,
the census is a true recount, and the run left no residue.
What does not hold is a label: the doc and the impl sidecar
both attribute the executed kernel to
`tools/linux-guest/build.sh` ("buildroot payload") -- the
carrier's own banner is Alpine `6.6.14-0-virt`, identical to
the committed stock `kernel/payloads/linux/bzImage`
(F-W25FX-REV-4, m). Four record/naming nits join it (literal
aggregate fields, a latent needle collision, an unchecked
ordering gate, a tracker-scope omission). Nothing found
impugns the mechanism's truth; the record of what ran is
wrong on two authored surfaces.

The marks land at the doc's OWN line numbers: the `w25fz`
hush trio at :30330/:31246/:32017, `w25fx init` :32987,
`frk` :34009, `cwr` :35381, `exe` :36828, `wat` :38039,
`ech` :38855, `cow` :39693, `all` :41257, and the
`w25fx done` census at :86694 -- wire order
init < frk < cwr < exe < wat < ech < cow < all < census.
The six census fields each equal their raw mark count in the
carrier -- 1 each, not synthesized -- and neither the sibling
families nor the `w25fx all` line's literal fields can satisfy
a counted needle. The fail-loud lines (`w25fx pipe fail`,
`w25fx frk fail`, `w25fx xms`) never emitted.

Findings:

- **F-W25FX-REV-1 (n)** the `w25fx all` aggregate prints its
  six stage fields as compile-time literals -- the persona
  emits `"w25fx all frk=1 cwr=1"` + `" exe=1 wat=1 ech=1
  cow=1 ok="` verbatim and derives only `ok` (`w == c &&
  exited && xst == 90 && e == -10 && fx_canary == 0x1111`).
  The doc presents the line as "the persona's own stage
  accounting"; a hypothetical double-run or silently skipped
  leg would print identical stage numbers with only `ok`
  differing. Same class as F-W25SIG-REV-1.
- **F-W25FX-REV-2 (n)** latent prefix collision: the census
  needle `w25fx frk ` would count the persona's `w25fx frk
  fail` failure line as a fork mark -- the counted prefix does
  not distinguish success from failure. This run emitted only
  `frk rc=374`, so the census is accurate; the needle shape is
  what is wrong. Same class as F-W25SIG-REV-5.
- **F-W25FX-REV-3 (n)** the frk<cwr ordering gate is
  unverified at its own boundary: the child runs
  `w25_dup2(go1[0], W25_FD_GO);` then `w25_read(W25_FD_GO,
  &byte, 1);` with BOTH return values discarded. A failed dup2
  or a 0/-errno read lets the child proceed unblocked, emit
  `cwr` before the parent's `frk`, and break the ordering the
  source comment sells ("`frk` provably precedes `cwr`").
  The order held this run; the gate's wiring is what is wrong.
- **F-W25FX-REV-4 (m)** payload provenance mislabeled on two
  authored surfaces. The doc's Evidence paragraph claims a
  "buildroot payload via `tools/linux-guest/build.sh`" and the
  impl sidecar claims `payload:
  target/linux-guest/{bzImage,initramfs.cpio} from
  tools/linux-guest/build.sh`. The carrier's guest banner is
  `Linux version 6.6.14-0-virt (buildozer@build-3-19-x86_64)
  #1-Alpine` at :7254 -- the SAME banner strings inside the
  committed stock `kernel/payloads/linux/bzImage`. `build.sh`
  fetches Buildroot 2026.08 and produces a linux 7.1.13
  bzImage; it cannot have produced the kernel that ran.
  Neither member of the used pair came from build.sh: the
  bzImage is the stock payload, the initramfs is the lane's
  own pack script's output (the doc itself calls the stock
  payload's /init "a busybox shell" at :18). Sibling
  w25-rtc-wallclock names the identical payload honestly
  ("Alpine 6.6.14-0-virt payload").
- **F-W25FX-REV-5 (n)** the TRACK-U `| w25-fork-exec |`
  scope cell enumerates the lane's authored surfaces
  (TRACK-U +1 END row, lib.rs x3, loader re-aim, linux_leg,
  the tools trio) but omits the `.gitignore` negations
  (`!kernel/logs/w25-fork-exec/**/*.{log,txt}`, .gitignore
  :831-834) that every w25 sibling row names. Same class as
  F-W25SIG-REV-4.

## Per-claim re-derivation

### (a) carrier identity + clean run -- VERIFIED

86,705 lines; sha256
`d8f2447b01a1ecca6a4866604a3e5e4e9550efee8b2bf56c2926b17c13eed910`
matches `.cmd.txt` `iter1_log_sha256` byte-for-byte;
`iter1_terminal_marker=observed`, `marker_misses=0`,
`exit_status=0`; guest banner `Linux version 6.6.14-0-virt
(buildozer@build-3-19-x86_64) #1-Alpine` at :7254; teardown
`[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT` is the
last line. Six fault signatures (`Kernel panic`, `BUG:`,
`Oops`, `general protection fault`, `WARNING:`, `segfault at`)
each count zero. The persona emits 11 `veridian-ldd guest:`
lines (3 hush + 8 marks) among 22 `[guest]`-prefixed lines;
the rest are kernel printk passthrough.

### (b) the verbatim chain -- VERIFIED at doc's own line numbers

Every doc-cited mark was re-extracted from the committed bytes
and sits at its claimed 1-based line:

    :30330 w25fz printk-mute rc=1
    :31246 w25fz echo-off n/a
    :32017 w25fz mounts=0
    :32987 w25fx init pid=1 ppid=0
    :34009 w25fx frk rc=374 pv=4369
    :35381 w25fx cwr pid=374 ppid=1 ov=4369 cv=8738
    :36828 w25fx exe pid=374 ppid=1 argc=3 aok=1 eok=1
    :38039 w25fx wat rc=374 st=00005a00 ex=90
    :38855 w25fx ech rc=-10
    :39693 w25fx cow pv=4369
    :41257 w25fx all frk=1 cwr=1 exe=1 wat=1 ech=1 cow=1 ok=1
    :86694 w25fx done: frk=1 cwr=1 exe=1 wat=1 ech=1 cow=1

Wire order verified on the committed bytes:
init < frk < cwr < exe < wat < ech < cow < all < census.

### (c) census honesty + the negative check -- VERIFIED

`w25fx done` fields re-derived from raw counts in the carrier:
`frk`/`cwr`/`exe`/`wat`/`ech`/`cow` each count exactly 1 mark.
A leg that never fired would recount 0 -- each field is
individually required. The `w25sz`/`w25sg` persona families,
the parked-leg censuses (`w25p done`, `w25sh done`, `w25sig
done`), the `w25fx all` line's literal fields, and the census
line itself cannot satisfy a spaced `w25fx <stage> ` needle.
The fail-loud emit set (`w25fx pipe fail`, `w25fx frk fail`,
`w25fx xms`) is absent from the carrier -- each census leg
fired through the success path. No cross-run residue: exactly
one `w25fx init`, one `w25fx all`, one `w25fx done`. The
tail-flush mirror scans `uart.line(uart.pending())` -- the
unterminated remnant only -- so the THR arm + mirror cannot
double-count a completed line.

### (d) field decode arithmetic -- VERIFIED

- `frk rc=374` binds the fork(2) return = the child pid; the
  child's own getpid corroborates (`cwr pid=374`,
  `exe pid=374`, and the reap `wat rc=374`). `rc=374` is
  genuinely the child pid, not a wrapper convention.
- `ppid=1` on both child lines names init parentage -- the
  init persona is pid 1, so fork's natural parentage already
  lands the child under init. (The claim "reparented to
  ppid=1" is loose phrasing; the doc itself claims only the
  observed ppid.)
- `wat st=00005a00` decodes under real waitpid encoding:
  `st & 0x7f == 0` (WIFEXITED), `st & 0x80 == 0` (no core),
  `(st >> 8) & 0xff == 0x5a == 90` (WEXITSTATUS) -- and the
  persona's printed `ex=90` agrees. The status word is a
  kernel-written value the persona cannot fabricate.
- `ech rc=-10` is -ECHILD: the second `wait4(c, &st, WNOHANG)`
  on an already-reaped pid returns -ECHILD -- proof the
  zombie was consumed, not double-waitable. The name matches
  the mechanism.
- `cow pv=4369` is the parent's canary page still reading
  0x1111 after the reap; paired with `cwr ov=4369` (the child
  read the SHARED pre-write value) and `cv=8738` (its private
  0x2222 write), it bounds real copy-on-write separation.
- `all ok=1` derives from `(w == c) && exited && xst == 90 &&
  e == -10 && fx_canary == 0x1111` -- parent-observable facts
  only. The stage fields beside it are literals (F-1).

### (e) persona honesty -- VERIFIED

`w25-fx-init.c` runs the documented sequence over raw x86_64
syscalls via `w25-proc-uart.h` (carried byte-identical from
w25-process-lifecycle, sha256 `3dd9079c...`): numbers
verified field-by-field -- read 0, write 1, close 3, ioctl 16,
pipe 22, dup2 33, getpid 39, fork 57, execve 59, wait4 61,
getppid 110, mount 165, ioperm 173, exit_group 231, plus
WNOHANG 1. The init persona hushes under `w25fz` (all three
marks emitted), plants `fx_canary = 0x1111`, pipes the go-gate,
forks; the child dup2s the read end to fd 7 and blocks on the
go-byte (rcs unchecked -- F-3), reads the shared canary, writes
0x2222, execve's `/bin/w25fxc` with
`{"w25fxc","ARGX","TWO=2"}`/`{"W25FX_TAG=fork-exec",
"W25FX_IDX=7"}`, or on exec miss emits `w25fx xms` + exit 127
(fail-loud). The parent emits `frk` BEFORE releasing the
go-byte, blocks in wait4, decodes `(st & 0x7f)` /
`(st >> 8) & 0xff`, re-waits WNOHANG for -ECHILD, then reads
its own canary. Emit path is ioperm'd COM1 whole-line writes
-- no printk, no host scripting.

`w25-fx-child.c` is a real second program: `_start` hands the
kernel-built entry stack (`movq %rsp`) to `w25_main`, which
reads `argc = sp[0]`, argv pointers at `sp[1..argc]`, and the
envp window at `&sp[argc+2]`; `aok` requires argc==3 plus
byte-equal argv strings, `eok` requires both envp entries and
a NULL terminator; the exit select is `aok ? (eok ? 90 : 92)
: 91` -- exit 90 exists only when BOTH verifications passed
inside the new image. The pack script builds two distinct
`-nostdlib` statics (`/init` + `/bin/w25fxc`) and packs a newc
initramfs with dev/console(5:1), dev/null(1:3), dev/ttyS0(4:64)
nodes.

### (f) real-syscalls proof -- VERIFIED

The chain ran on a real guest kernel: the banner is the
committed stock payload `kernel/payloads/linux/bzImage`
(Alpine 6.6.14-0-virt -- grep-verified inside the committed
binary). The kernel-returned values cannot be persona-
fabricated: fork's `rc=374` is a kernel-chosen pid, the wait4
status word `0x5a00` is kernel-written, `-ECHILD` is a kernel
errno, and the child's `pid=374 ppid=1` are getpid/getppid
calls made INSIDE the exec'd image -- so pid continuity across
the exec boundary is kernel state, not convention. Both
persona binaries rebuild here to distinct ~10 KB statics
(init 10,512 B, child 9,672 B) whose disassembly carries real
`syscall` instructions (fork `mov $0x39`, execve `mov $0x3b`,
exit_group `mov $0xe7`). Nothing synthetic stands in for a
syscode path: the only host-side pieces are the pack script
(build-time) and the vmm_smoke census (observer, test domain).

### (g) census machinery -- VERIFIED

`linux_leg.rs` declares six `w25fx_*` counters; the THR-fed
line arm scans `w25fx frk ` / `cwr ` / `exe ` / `wat ` /
`ech ` / `cow ` (each `+= 1` appears exactly twice -- THR arm
+ tail-flush mirror), and the teardown print
`w25fx done: frk= ... cow=` lands with the sibling censuses.
Consumer `feed()`/`line()`/`pending()` semantics verified --
`pending()` is the unterminated-byte remnant only. The leg's
census arms add zero host-visible bytes beyond the one
PT_LOAD page the loader re-aim records.

### (h) stage_span re-aim -- VERIFIED live

Re-measured the union ELF at both tips on this tree
(`RUSTFLAGS="-Tagent.ld --entry=_start -z max-page-size=4096
relocation-model=static code-model=small --static
--no-dynamic-linker" cargo +nightly-2026-09-02 build -p
vmm_smoke --target x86_64-unknown-none --release --features
w22-virtio-console`, then readelf raw-phdr page-span + 16
stack + DDENV): pre-lane `de260a897` ELF = 119 PT_LOAD
(96+12+11) demand 136; fused `b202c7d21` ELF = 120 PT_LOAD
(97+12+11) demand 137. `init/src/loader.rs` carries
`limit: 4025` with the verbatim provenance comment
("union ELF re-measure 120 PT_LOAD (97+12+11) + 16 stack +
DDENV = demand 137 (the lane's census machinery adds +1 page
over the 136 aim); inside fence 4025..4096") -- both numbers
reproduce live. The loader's denial line exists
(`[loader] staging demand %u exceeds declared span %u..%u;
denied`).

### (i) TRACK-U row -- VERIFIED with one record nit (F-5)

The `| w25-fork-exec |` row's claims check out: the loader
denial story, the census machinery shape, the pin/test count
(7 tests), the lib.rs admit list, the carrier sha/lines. The
single nit: the scope cell omits the `.gitignore` negations
(.gitignore :831-834) every w25 sibling row names.

### (j) .gitignore negations -- VERIFIED

`!kernel/logs/w25-fork-exec/**/*.log` and
`!kernel/logs/w25-fork-exec/**/*.txt` both committed
(.gitignore :833-834, under the :831 lane comment) -- the
carrier log + `.cmd.txt` land under them.

### (k) merge window + scope -- VERIFIED

`git diff --name-only de260a897..b202c7d21` = 13 files:
`.gitignore`, TRACK-U, the lane doc, `init/src/loader.rs`,
the carrier log + its `.cmd.txt`, the lane sidecar, `lib.rs`
+ the impl pin, the pack script, `w25-fx-child.c`,
`w25-fx-init.c`, `linux_leg.rs`. Production prefixes reduce to
exactly the declared five -- zero `kernel/src`/`shared` bytes.

### (l) checked, no defect -- waived list

- `ech` names the -ECHILD re-wait; `cow` names copy-on-write
  separation -- both field names match their mechanisms.
- The COW evidence distinguishes write-protect/copy from
  shared write-back (pv would read 0x2222 otherwise); it
  cannot distinguish a lazy COW fault from an eager copy at
  fork -- a distinction the doc does not claim.
- The child does not verify argv[3]==NULL or the auxv words;
  the doc claims only the enumerated fields (argc, argv
  strings, envp entries, envp terminator). Waived -- nothing
  claimed is unverified.
- The task's "reparented to ppid=1" is loose phrasing; the
  child is forked by pid 1 (never reparented). The doc claims
  ppid=1 only. Waived.
- `timestamp_start == timestamp_end` in the carrier `.cmd.txt`
  is the sibling convention (7 of 9 w25 carriers identical) --
  the wrapper writes both stamps post-run. Waived.
- The second banner-ish text at :41450 is the w9 leg's guest
  logbuf dump (`w9 logbuf hit @gpa=...` -- a copy of the
  printk ring buffer), not a second guest boot. Waived.
- The `w25sig done: ins=0 ...` sibling census correctly reads
  zeros -- that persona was not in this run. Honest zeros.
- The doc's "the persona's own stage accounting agrees" --
  the `ok=` bit IS derived; the six stage fields are not.
  Covered by F-1.
- Persona hush marks `w25fz` are uncounted-context emits; all
  three fired. The printk-mute `rc=1` (bytes written) is the
  honest form.

## Defect pins (assert FIXED state -- expected-red until corr)

`kernel/tests/r01a-host/src/r_rev_w25_fork_exec.rs`
carries 11 green re-derivation pins + 5 `defect_*` pins:

- `defect_n_w25fx_rev1_all_stage_fields_literal` (F-1)
- `defect_n_w25fx_rev2_frk_fail_prefix_collision` (F-2)
- `defect_n_w25fx_rev3_go_pipe_gate_rcs_unchecked` (F-3)
- `defect_m_w25fx_rev4_payload_provenance_mislabeled` (F-4)
- `defect_n_w25fx_rev5_tracker_gitignore_missing` (F-5)

## Gates

- paired pin suite (`cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib`): base vs HEAD
  FAILED-set diff -- own pins 11 green + 5 defect red-by-design,
  per `kernel/logs/rev-w25-fork-exec/suite-failed-diff.txt`
  and the sidecar
  `kernel/logs/solo-integration/rev-w25-fork-exec.cmd.txt`.
- `bash tools/check-abi-freeze.sh` -- tail in sidecar.
- `cargo build -p vmm_smoke --target x86_64-unknown-none
  --release --features w22-virtio-console` -- tail in sidecar.
- US-ASCII on all authored bytes.
## Corrective addendum (corr-w25-fork-exec)

All five findings are addressed on `corr/w25-fork-exec`
(branched off the `wave1/integration` tip carrying this
review's merge, `38b43822b`). Finding text above is
unchanged; the rows name where each correction landed.
F-W25FX-REV-1 and F-W25FX-REV-3 are machinery corrections on
the persona (`tools/linux-guest/src/w25-fx-init.c` +
`w25-fx-child.c`), F-W25FX-REV-2 narrows the leg census arms,
and F-W25FX-REV-4/F-W25FX-REV-5 are claim-text corrections --
no corrective carrier re-run is owed: the emitted wire bytes
on every run-exercised path are byte-identical (the derived
stage fields print the same `=1` values this run produced),
the persona's emit order and mark text are unchanged (the new
`gof` fail-loud marks and the st2 ledger bytes never appear
on the UART -- pipe bytes ride the kernel channel, not the
console door), and the committed carrier stays the runtime
evidence under the frozen pins. Zero `kernel/src`/`shared`/
`init`/`libveridian` bytes.

| id | status | closure |
| --- | --- | --- |
| F-W25FX-REV-1 | CLOSED | Every `w25fx all` stage field in `tools/linux-guest/src/w25-fx-init.c` is derived from recorded state: `frk` <- `(c > 0)` (the fork rc), `wat` <- `(w > 0)` (the reap rc), `ech` <- `(e == -10)` (the -ECHILD rc), `cow` <- `(fx_canary == 0x1111)` (the separation read), and `cwr`/`exe` count real stage-confirm bytes on a new child->parent status pipe (`st2`, dup2'd onto fd 8): the pre-exec image pushes `'C'` after its `cwr` emit, the exec'd image pushes `'E'` after its `exe` emit through the exec-preserved descriptor -- itself fd-persistence-across-exec evidence. The parent drains the pipe post-reap (`w == c` gates EOF: the reaped child's fds are all closed), so the drain cannot hang, and `ok` now requires `n_cwr == 1 && n_exe == 1`. A skipped stage reads 0 and a doubled one reads 2 -- no per-stage literal remains; the emitted line is byte-identical to the frozen carrier's (`w25fx all frk=1 cwr=1 exe=1 wat=1 ech=1 cow=1 ok=1`). Re-derived in `corr_rev1_all_stage_fields_derived`. CAVEAT, integrator-owned: the defect pin's re-anchors `init.contains("w25fx all frk=1 cwr=1")` + `init.contains(" exe=1 wat=1 ech=1 cow=1 ok=")` literally contain the substrings its FIXED assert forbids (`all frk=1 cwr=1`, `exe=1 wat=1 ech=1 cow=1`) on the same surface -- the conditions are mutually exclusive and the pin cannot pass under any tree state; the semantic obligation is what the corr pin re-derives. |
| F-W25FX-REV-2 | CLOSED | Both `w25fx frk ` census arms in `vmm_smoke/src/linux_leg.rs` (the THR-fed line arm and the tail-flush mirror) now exclude `frk fail` -- the persona's `w25fx frk fail` abort mark can no longer count as a fork stage. The needle itself is kept (it is the frozen pins' own re-anchor) and the persona's emit is unchanged. Re-derived in `corr_rev2_frk_fail_excluded`. |
| F-W25FX-REV-3 | CLOSED | Every gate syscall's rc in the child's serializer path is now CHECKED: `w25_dup2(go1[0], W25_FD_GO)` must return fd 7, `w25_dup2(st2[1], W25_FD_ST)` must return fd 8, and `w25_read(W25_FD_GO, &byte, 1)` must return 1 -- each failure is fail-loud (`w25fx gof d`/`gof s`/`gof r` marks + `_exit(125)`/`124`/`123`), so a broken gate can no longer slip `cwr` past `frk` silently. The parent's release write is checked too (`w25fx gof p`). Re-derived in `corr_rev3_gate_rcs_checked`. CAVEAT, integrator-owned: the defect pin's re-anchors `init.contains("w25_dup2(go1[0], W25_FD_GO);")` + `init.contains("w25_read(W25_FD_GO, &byte, 1);")` literally contain the bare-statement strings its FIXED assert forbids on the same surface -- the conditions are mutually exclusive and the pin cannot pass under any tree state; the semantic obligation is what the corr pin re-derives. |
| F-W25FX-REV-4 | CLOSED | Both provenance surfaces now name the executed kernel as the committed stock Alpine `6.6.14-0-virt` `kernel/payloads/linux/bzImage`: `docs/tracku/W25_FORK_EXEC.md`'s Evidence paragraph carries a provenance correction naming the Alpine stock payload (the carrier's own banner reads "Linux version 6.6.14-0-virt ... (Alpine 13.2.1...)"), and `kernel/logs/solo-integration/w25-fork-exec.cmd.txt`'s payload cell names the same + labels the prior "tools/linux-guest/build.sh" attribution a mislabel (build.sh produces a pinned-Buildroot pair and was never invoked). The frozen carrier banner and the stock-payload grep are untouched. Re-derived in `corr_rev4_payload_provenance`. |
| F-W25FX-REV-5 | CLOSED | The TRACK-U `| w25-fork-exec |` impl row's scope cell now names the `.gitignore` negations `!kernel/logs/w25-fork-exec/**/*.{log,txt}` -- the same form every w25 sibling row uses. Re-derived in `corr_rev5_tracker_names_gitignore`. |

Defect pins: `defect_n_w25fx_rev1_all_stage_fields_literal`,
`defect_n_w25fx_rev2_frk_fail_prefix_collision`,
`defect_n_w25fx_rev3_go_pipe_gate_rcs_unchecked`,
`defect_m_w25fx_rev4_payload_provenance_mislabeled`, and
`defect_n_w25fx_rev5_tracker_gitignore_missing` assert the
corrected states; rev2/rev4/rev5 flip green on this branch
with zero edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w25_fork_exec.rs`.
Rev1 and rev3 stay red-by-shape -- their re-anchors are
self-contradictory under any tree state (see the F-1 and
F-3 rows); re-aiming them is an integrator-owned heal on
the frozen review file, outside this lane's scope.
