# REVIEW: w25-process-lifecycle -- hostile independent re-derivation

Lane `rev-w25-process-lifecycle` (branch `rev/w25-process-lifecycle`).
Subject: `w25-process-lifecycle` merged on `wave1/integration` at
`29b796009` (merge parents `a91e1b83e`/`d6ff2b376`; the impl lane
branched off `16dd14b4f`). Doc `docs/tracku/W25_PROCESS_LIFECYCLE.md`;
evidence under `kernel/logs/w25-process-lifecycle/` -- canonical
`carrier-release.host-smp1-m768.log` (sha256
`9dcce1f95a4deba5d05a622eee1f882c283efda20bf32d37e729c156626bfaf2`,
102,791 lines, `exits=17286`; matches the committed `.cmd.txt`), plus
`baseline-denial-d133.host-smp1-m768.log` (230 lines, sha256
`4f23e97c51826cd75d6d279d8fcfa7de42e8a2f43da7414f09801c8e39efadb5`,
the demand-133 span denial -- sha recorded in the impl sidecar, no
`.cmd.txt` sibling). Impl pin
`kernel/tests/r01a-host/src/r_w25_process_lifecycle.rs` (8 tests).
Impl production delta (merge first-parent diff
`a91e1b83e..29b796009`): `vmm_smoke/src/linux_leg.rs`,
`init/src/loader.rs` (stage_span re-aim only),
`tools/linux-guest/src/w25-proc-{init,exit,hold}.c`,
`tools/linux-guest/src/w25-proc-uart.h`,
`tools/linux-guest/pack-w25-proc-initramfs.sh` -- zero
`kernel/src`/`shared` bytes, as claimed.

Basis: independent re-derivation from the committed log bytes, the
merged `vmm_smoke`/persona sources, and the guest kernel semantics for
v7.1.13 (Buildroot uclibc toolchain banner :12444 -- task_struct walk
offsets verified against the leg's own INIT_TASK/tasks/pid/state/comm
constants). Every logged line quoted here was extracted from the
committed log bytes. The persona binaries were rebuilt locally with
the pack script's exact gcc flags and string-compared to prove which
binary could emit which marker.

## VERDICT: SOUND -- 0 critical / 0 major / 0 minor / 7 notes

Every substantive claim re-derives SOUND end to end, including all
three refutation targets (below). The fork return and child pid are
honest (`w25pl fork rc=46 child=46` prints the same variable twice;
the wire line can only be the parent's because the c==0 branch execve's
without printing); the exec marker is emitted by a DISTINCT binary
(`/init`'s own binary carries `w25pc exec miss` but provably NOT
`w25pc exec pid=` / `w25pc exit 42` -- rebuilt and string-verified);
the wait demonstrably blocked (a WNOHANG control probe prints
`st=00000000` while the child verifiably lives, the child emits
`w25pc exit 42` immediately before `exit_group(42)`, and the parent's
blocking wait4 can only return after death -- wire order exit :51683
then wait :53548); the status decode is real arithmetic on the raw
`st=00002a00` (exited=(st&0x7f)==0, xst=(st>>8)&0xff=0x2a) -- not a
hardcoded print; and the w16 task census is a real tasks-for-list walk
that finds the held second child as a live task_struct (`pid=47
comm=w25hold`) while the reaped first child `pid=46` is absent.

The seven findings are narration/record class: the sidecar undercounts
the `w25pz` diagnostics (2 lines, not 1), quotes the loader denial
line non-verbatim, and cites a `payload staging FAILED` log line that
no committed log contains (the committed denial run died at the
ELF-span check, earlier in the loader); the TRACK-U row's chain
quote overstates the pin's asserted edge set; the sidecar's attempt
numbers disagree with the TRACK-U row's; the persona's done-line
`xst=42` is a literal rather than the decoded field; and the denial
carrier lacks a `.cmd.txt` run header. None touch a claimed
mechanism.

## Per-claim re-derivation

### (a) persona = three distinct -nostdlib statics -- VERIFIED at the binary level

- `pack-w25-proc-initramfs.sh:27-29` runs three separate gcc
  `-static -nostdlib` invocations producing `init`, `bin/w25exit`,
  `bin/w25hold`; a python block writes three distinct newc cpio
  entries (`/init`, `/bin/w25exit`, `/bin/w25hold`) plus dev nodes.
- Rebuilt locally with the same flags: `init` 10,584 B, `w25exit`
  9,648 B, `w25hold` 9,552 B, three different sha256s. `strings` on
  the `/init` binary contains `w25pc exec miss` and `w25ph exec miss`
  (the failure paths) but NOT `w25pc exec pid=`, `w25pc exit 42`, or
  `w25ph hold pid=`; `w25exit` carries the first two, `w25hold` the
  third. The wire lines `w25pc exec pid=46 ppid=1` :50686 and `w25ph
  hold pid=47 ppid=1` :56291 therefore provably came from the
  execve'd children -- a re-exec-self or a single-binary persona
  cannot explain them (the strings do not exist in /init).
- The exec-miss markers are absent from the carrier (grep-verified):
  no `exec miss` line exists -- both execve calls succeeded.

### (b) fork rc + child pid honest -- VERIFIED

- `w25-proc-init.c`: `c = w25_fork()` (inline syscall 57 with proper
  rcx/r11 clobbers in `w25-proc-uart.h`); the `c == 0` branch pipes,
  dup2's, and execve's -- it cannot reach the print. The parent's
  line prints `rc=` and `child=` from the SAME variable `c`
  (w25-proc-init.c:141-147) -- the two equal fields `rc=46 child=46`
  on the wire (:47954) are the honest fork return + child pid, not
  two independently printed numbers.
- `w25pl init pid=1 ppid=0` :46575 is getpid/getppid verbatim --
  ppid=0 is correct for pid 1.

### (c) child-side exec marker + _exit(42) -- VERIFIED

- `w25-proc-exit.c` blocks on `w25_read(0)` (go-pipe gate), prints
  `w25pc exec pid=` + real getpid/getppid, prints `w25pc exit 42`,
  then `w25_exit_group(42)` (syscall 231). Wire order on the carrier:
  exec line :50686 -> exit line :51683 -- the exit marker precedes the
  death by construction.
- Syscall numbers audited against the x86_64 table: fork=57,
  execve=59, wait4=61, exit_group=231, getpid=39, getppid=110,
  pipe=22, dup2=33, pause=34 -- all correct
  (w25-proc-uart.h:116-132).

### (d) waitpid BLOCKED, status decoded, not hardcoded -- VERIFIED

- Control probe: parent calls `wait4(c, &st, WNOHANG)` BEFORE
  releasing the child and prints `w25pl wait0 rc=0 st=00000000`
  :49374 -- rc=0 + zeroed status while the child is verifiably alive
  (its exec line had already printed :50686, exit had not). This is
  the honest "no status yet" control.
- Parent then writes the go byte `g` (w25-proc-init.c:184), calls
  blocking `wait4(c, &st, 0)` on a zeroed `st`, and decodes:
  `exited = (w > 0 && (st & 0x7f) == 0)`, `xst = (st >> 8) & 0xff`,
  `ok = (w == c) && exited && xst == 42` (:190-201). The printed
  `w25pl wait rc=46 st=00002a00 exited=1 xst=42` :53548 carries the
  RAW status word `st=00002a00` (0x2a00 = 42<<8) plus the decoded
  fields -- a fabricated print would not need to carry st verbatim,
  and the WNOHANG line proves st was 0x0 until the child died.
- Blocking proven two ways: wait4(...,0) cannot return before the
  child exits; and the child's exit marker immediately precedes
  `exit_group(42)`, so wire order `w25pc exit 42` :51683 < `w25pl
  wait rc=46` :53548 means the wait-return landed after death. A
  waitpid that returned early would have printed first -- it did
  not.

### (e) getpid/getppid printed on every side -- VERIFIED

`w25pl init pid=1 ppid=0` :46575; `w25pc exec pid=46 ppid=1` :50686;
`w25ph hold pid=47 ppid=1` :56291. All three sides print both, and
the parentages are correct (both children ppid=1).

### (f) second fork + held child + kernel-side task census -- VERIFIED

- `w25pl fork2 rc=47 child=47` :54982; the child execve's
  `/bin/w25hold`, prints `w25ph hold pid=47 ppid=1` :56291, writes
  the fd9 ack, and parks in `for(;;) pause()`.
- `w16 post-userspace` task census is a real tasks-for-list walk
  (INIT_TASK head `w16 tasks head=0xffff888003dcb2e8` :102655,
  cr3-translated reads at tasks=0x528/pid=0x5f0/state=0x18/
  comm=0x7c8 offsets in `vmm_smoke/src/linux_leg.rs`:3270+): 84
  tasks walked, `w16 task pid=47 comm=0x646c6f68353277` :102740 --
  the comm bytes decode little-endian to `w25hold`; `pid=46` has NO
  line (grep-verified absent: the first child was reaped). A census
  that only mirrored persona claims could not distinguish the live
  held child from the dead one -- this one does.

### (g) leg census fields vs print sites -- VERIFIED, none fabricated

`w25p done: pl=6 pc=2 ph=1 cx=1` :102782. All four counters have
real declarations (`let mut w25p_pl/pc/ph/cx`, linux_leg.rs:9945-9948)
and real scan sites: the THR-line arm :12013-12024 counts
`w25pl `/`w25pc `/`w25ph ` with the nested `w25pc exit` into cx, and
the tail-flush mirror :15483-15494 counts the last pending line; the
print site is :16142. Values check out against the wire: pl=6
(init/fork/wait0/wait/fork2/done), pc=2 (exec/exit), ph=1, cx=1.
The garbled `w25pcz`/`w25pz` lines do not match any arm substring.

### (h) stage_span union re-aim disclosed -- VERIFIED

Merged tip `stage_span { base: 3888, limit: 4021 }` with the
`Re-aim (w25-rtc-wallclock)` tag on the limit line and the
`Re-aim (w25-process-lifecycle)` comment block (loader.rs:2631-2637)
naming the 116-PT_LOAD re-measure `93 + 12 + 11` -> demand 133. The
committed denial log carries the loader's own verbatim denial
`[loader] staging demand 133 exceeds declared span 3888..4018; denied`
:220, and its initramfs size (17,786,880 B :13) vs the carrier's
15,104,000 B shows the ~2.7 MB glibc-cpio persona the -nostdlib
pivot replaced.

## Refutation pass -- all three targets survive

1. **Could `xst=42` be a hardcoded print rather than waitpid's
   decode?** No for the wait line: `st` is zeroed, wait4 fills it,
   `st=00002a00` is printed raw and the fields are arithmetic on it;
   the WNOHANG control line shows st=00000000 while the child lives.
   Yes for the done line -- its ` xst=42` IS a literal
   (w25-proc-init.c:245; F-W25PL-REV-6) -- but the `ok=` next to it is
   the computed predicate and the wait line already carried the real
   decode. Cosmetic wart, not fabrication.
2. **Does execve run a real distinct binary or re-exec self?**
   Distinct: three separate gcc builds, three sha256s, and /init's
   binary lacks the `w25pc exec pid=`/`w25pc exit 42`/`w25ph hold
   pid=` strings that appear on the wire (it carries only the
   `exec miss` failure strings, which are absent from the log).
   If execve had failed, `w25pc exec miss`/`w25ph exec miss` +
   exit(127) would be on the wire instead.
3. **Any fabricated ordering (parent print before child exit)?** No:
   the chain's raw line order is init :46575 < fork :47954 < wait0
   :49374 < pc_exec :50686 < pc_exit :51683 < wait :53548 < fork2
   :54982 < hold :56291 < done :58231 < census :102782. The wait
   necessarily follows the child's exit; the go-pipe gate forces
   wait0 < exec too (the child cannot print its exec line until the
   parent releases the byte after its WNOHANG probe).

## Checked and waived (not findings)

- `w25pl wait0 rc=0` is the real WNOHANG return (0 = no child
  exited), not the pid -- the pin asserts only `st=00000000`, which
  is the load-bearing field. Waived.
- The rc fields clamp errors to zero (`w0 < 0 ? 0 : w0`,
  `w < 0 ? 0 : w`, `h < 0 ? 0 : h`) -- a failed wait would print
  rc=0 with st=0 and ok=0, self-exposing; on the wire every value
  is real. Waived.
- `wait rc=46` is `w == c` -- wait4 returns the reaped pid on
  success; honest. Waived.
- The garbled `?veridian-ldd guest:e w25pcz prhintk-omute` :43137
  and the `w25pz`-prefixed diagnostics are uncounted by design
  (pz namespace), and the `w25pcz` garble does not match the `w25pc `
  arm substring -- census unaffected. Waived.
- `w4 guest halt after exits=4856` :34308 is an early-boot idle
  halt before userspace bound; the run continued to exits=17286 and
  the terminal bound was `w15 post-userspace bound: 8192 kernel
  exits` :102652. Waived.
- The census comm print `comm=0x646c6f68353277x0x0`-style double
  field join (`0x74696e690x0` on the pid=1 line) is a print-shape
  wart of the w16 walk, not a data defect. Waived.
- `w18`-style syscall numbering of the persona's own syscalls is
  not claimed; the wire markers are the evidence surface, syscall
  numbers audited only at the source level. Waived.
- The `w16 task pid=1 ... oncpu=0 stack=0xffffc9000000c000` +
  `w16 pid1 ptregs cs=0x33 ip=0x4016a2` lines show pid1 parked in
  its pause loop; consistent with `for(;;) pause()` after the done
  line. Waived.

## Findings census

**0 critical / 0 major / 0 minor / 7 notes.**

- **F-W25PL-REV-1 (n)**: the sidecar's CENSUS block records
  `w25pz lines 1` -- the carrier actually carries TWO clean `w25pz`
  lines (`w25pz echo-off rc=0` :44308, `w25pz mounts=0` :45296) plus
  the garbled `w25pcz` line :43137. Undercounted record. FIXED: the
  sidecar names 2 (or names the garble explicitly).
- **F-W25PL-REV-2 (n)**: the sidecar quotes the denial as
  `stage_demand 133 exceeds span limit` -- the loader's literal line
  on the committed denial log is `[loader] staging demand 133
  exceeds declared span 3888..4018; denied` (:220). Non-verbatim
  quote presented as a quote. FIXED: the sidecar carries the literal
  wording.
- **F-W25PL-REV-3 (n)**: the sidecar's payload note and TRACK-U row
  cite `payload staging FAILED -- domain runs payload-less` as the
  committed evidence for the glibc-overflow pivot -- but grep across
  every committed log finds ZERO occurrences of that marker. The
  committed denial run died at the ELF-span check
  (`stage_demand_fits` :3910), which precedes the payload-window
  bound (:3495) and the `payload staging FAILED` print (:4639) in
  loader order -- the payload failure is plausible but unevidenced;
  the evidenced mechanism is the span denial. FIXED: the note names
  the ELF-span denial (or the claimed log is committed).
- **F-W25PL-REV-4 (n)**: the TRACK-U row's pin census names the
  "wire-order chain
  (init<fork<wait0<pc_exec<pc_exit<wait<fork2<hold<done<cen)" -- the
  pin actually asserts a 9-edge set, not that chain (asserted:
  init<fork, fork<wait0, wait0<pc_exit, pc_exec<pc_exit,
  pc_exit<wait, wait<fork2, fork2<done, hold<done, done<cen): the
  quote adds two unasserted edges (wait0<pc_exec, fork2<hold) and
  drops two asserted ones (wait0<pc_exit, fork2<done). The carrier
  does satisfy the full chain verbatim, so the row is right about
  the wire and overstates the pin's coverage -- a reader diffing
  asserts vs the row finds two phantom edges. FIXED: the row names
  the real asserted edges, or discloses the two wire-observed ones
  as unasserted.
- **F-W25PL-REV-5 (n)**: the sidecar says `attempts 4-5` /
  `attempt 5's sleeps` for the byte-interleave observation where
  the TRACK-U row says `attempt three` for the same observation
  (and `attempt one` for the run the doc calls `the first carrier
  attempt`) -- inconsistent attempt numbering across authored
  records. FIXED: consistent naming.
- **F-W25PL-REV-6 (n)**: the persona's done line prints a literal
  ` xst=42` (w25-proc-init.c:245) rather than the decoded field --
  the wire line suggests a derivation it does not carry (the `ok=1`
  beside it IS computed, and the wait line carries the real decode).
  FIXED: the done line prints the decoded xst variable (or drops
  the field).
- **F-W25PL-REV-7 (n)**: `baseline-denial-d133.host-smp1-m768.log`
  (230 lines, sha256 `4f23e97c..`) is committed evidence with no
  `.cmd.txt` run-header sibling -- its sha256 is recorded in the
  impl sidecar :113, but the iteration/terminal-marker provenance
  the canonical carrier's `.cmd.txt` carries is missing (the
  F-W25PO-REV-4 precedent). FIXED: commit the `.cmd.txt` sibling.

## Defect pins (expected-red until corr-w25-process-lifecycle)

- `defect_n_w25pl_rev1_w25pz_count`
- `defect_n_w25pl_rev2_denial_quote_verbatim`
- `defect_n_w25pl_rev3_payload_failed_unevidenced`
- `defect_n_w25pl_rev4_chain_overstates_pin`
- `defect_n_w25pl_rev5_attempt_numbering`
- `defect_n_w25pl_rev6_done_xst_literal`
- `defect_n_w25pl_rev7_denial_cmdtxt_missing`
