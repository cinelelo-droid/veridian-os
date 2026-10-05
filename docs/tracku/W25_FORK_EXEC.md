# w25-fork-exec -- exec'd image verifies argv/envp in-context; COW + ECHILD proved e2e

Successor lane dispatched on `feat/w25-fork-exec` off
`wave1/integration` (tip `3615b1612`). Goal: extend the guest
fork/execve/waitpid chain (first proven by w25-process-lifecycle)
with the evidence that lane did not collect: the SECOND binary
verifies its own argc/argv/envp byte-exact off the kernel-built
entry stack inside the new address space; the child's pre-exec
copy-on-write write provably stays private (parent canary
survives); the reaped child's pid cannot be waited twice
(-ECHILD); and the task's pid is continuous across the exec
address-space switch. All work is tools + vmm_smoke-side (the leg
is declared test domain); zero kernel/src bytes.

## The persona (tools/linux-guest)

Two `-nostdlib` static binaries packed as a standalone initramfs
(`pack-w25-forkexec-initramfs.sh`; the stock payload's /init is a
busybox shell and cannot be this lane's driver). Same payload-
budget ruling as the sibling lanes: every call is a direct
x86_64 syscall through the shared `src/w25-proc-uart.h` door
(carried byte-identical; the ECHILD value prints signed via a
lane-local `fx_ln_long`).

- `/init` (`src/w25-fx-init.c`) -- the parent. Hush marks under
  the uncounted `w25fz` prefix (printk-mute / echo-off / mounts),
  `w25fx init`, installs a private page canary `fx_canary =
  0x1111`, arms a go-pipe, then `fork()`.
- child: dup2's the go read end onto fd 7, blocks on the
  go-byte (the wire-order serializer -- the parent's `frk` line
  is provably on the wire before the child's `cwr`), reads the
  inherited canary (`ov=4369`), writes `0x2222` into its own
  copy (`cv=8738`), emits `w25fx cwr`, then
  `execve("/bin/w25fxc", {"w25fxc","ARGX","TWO=2"},
  {"W25FX_TAG=fork-exec","W25FX_IDX=7"})`. Exec-miss falls back
  to `w25fx xms` + `_exit(127)` -- a fail-loud hatch, never a
  silent skip.
- `/bin/w25fxc` (`src/w25-fx-child.c`) -- the SECOND image,
  reached only through the parent's execve. Its `_start` reads
  the entry stack directly (`movq %rsp`): `argc`, `argv[]`,
  `envp[]`. It verifies in-image: `argc == 3`,
  `argv[0]=="w25fxc"`, `argv[1]=="ARGX"`, `argv[2]=="TWO=2"`,
  `envp[0]=="W25FX_TAG=fork-exec"`, `envp[1]=="W25FX_IDX=7"`,
  `envp[2]==NULL` -- then emits `w25fx exe` (its own
  getpid/getppid + argc + both verify bits) and exits
  `aok ? (eok ? 90 : 92) : 91`. The exit code is data-flow:
  `ex=90` on the parent's wire can only exist if BOTH the argv
  AND envp checks passed inside the new image.
- parent: emits `w25fx frk` (rc + canary view), releases the
  go-byte, `wait4(child, &st, 0)` -> `w25fx wat` (rc + raw
  status word + decoded WEXITSTATUS), re-waits with WNOHANG ->
  `w25fx ech` (rc, expected -10), reads its own canary ->
  `w25fx cow`, aggregates `w25fx all ... ok=`, parks in
  `pause()` (pid 1 must not exit). Post-corr
  (corr-w25-fork-exec, F-W25FX-REV-3): every gate syscall's rc
  is CHECKED -- both child dup2s, the go-byte read, and the
  parent's release write carry `w25fx gof {d,s,r,p}` fail-loud
  marks (+ `_exit(125/124/123)` on the child paths), so a
  failed gate can no longer slip `cwr` past `frk`.

Every marker goes raw on COM1 (ioperm + outb + THR-empty poll),
whole lines in a single pass -- the w19p discipline.

## What each mark proves (wire order, not claim)

1. `w25fx frk rc=374 pv=4369` -- fork returned the child pid;
   the parent sees its canary pre-write.
2. `w25fx cwr pid=374 ppid=1 ov=4369 cv=8738` -- the child's own
   getpid equals the parent's fork rc; it inherited 0x1111
   (fork shares the page) and its write landed as 0x2222 in its
   private copy.
3. `w25fx exe pid=374 ppid=1 argc=3 aok=1 eok=1` -- a binary
   never linked into /init is emitting (exec proof), under the
   SAME pid as pre-exec (the address-space switch is in-place,
   not a respawn), and the kernel-built entry stack verified
   byte-exact inside the new image.
4. `w25fx wat rc=374 st=00005a00 ex=90` -- wait4 reaped exactly
   the fork'd pid; `0x5a00` decodes WIFEXITED + WEXITSTATUS 90.
5. `w25fx ech rc=-10` -- the second wait on the consumed zombie
   returns -ECHILD: the reap was accounted exactly once.
6. `w25fx cow pv=4369` -- the parent's canary still reads
   0x1111 after the child's write+exec+exit: copy-on-write gave
   the child a private page, never the parent's.
7. `w25fx all frk=1 cwr=1 exe=1 wat=1 ech=1 cow=1 ok=1` -- the
   persona's own stage accounting agrees. Post-corr
   (corr-w25-fork-exec, F-W25FX-REV-1): each field is DERIVED
   from recorded state, never a compile-time literal --
   frk=`(c>0)`, wat=`(w>0)`, ech=`(e==-10)`,
   cow=`(fx_canary==0x1111)`, and cwr/exe count real bytes on a
   child->parent status pipe (the pre-exec image pushes 'C'
   after `cwr`; the exec'd image pushes 'E' through its
   exec-preserved fd 8 -- itself fd-persistence-across-exec
   evidence); the parent drains post-reap (`w == c` gates EOF).

## Leg-side census (vmm_smoke, test domain)

`linux_leg.rs` gains six `w25fx`-prefix stage scans in the
THR-fed line arm and the tail-flush mirror (`w25fx frk/cwr/exe/
wat/ech/cow`), and the teardown census prints
`w25fx done: frk= cwr= exe= wat= ech= cow=` -- model-side
attestation that every stage crossed the UART door, leg-verified
rather than guest-claimed. Post-corr
(corr-w25-fork-exec, F-W25FX-REV-2): both `w25fx frk ` arms
exclude the persona's `frk fail` abort mark -- the census counts
the fork STAGE, not the failure path.

## Evidence

Canonical: `kernel/logs/w25-fork-exec/carrier-release.host-smp1-m768.log`
(the stock Alpine 6.6.14-0-virt `kernel/payloads/linux/bzImage`
payload, the packed persona initramfs overlaid at
`target/linux-guest/initramfs.cpio`; 86,705 lines; sha256
`d8f2447b01a1ecca6a4866604a3e5e4e9550efee8b2bf56c2926b17c13eed910`).

Provenance correction (corr-w25-fork-exec, F-W25FX-REV-4): the
payload is the repo's committed stock Alpine 6.6.14-0-virt
`kernel/payloads/linux/bzImage` -- the carrier's own boot banner
reads "Linux version 6.6.14-0-virt (buildozer@build-3-19-x86_64)
(gcc (Alpine 13.2.1...) ...) #1-Alpine SMP". The prior
"buildroot payload via `tools/linux-guest/build.sh`" label was
wrong: build.sh produces a pinned-Buildroot image pair under
`target/linux-guest/` and was never invoked for this run; the
runner's `target/linux-guest/bzImage` was staged from the
committed payload verbatim.

Verbatim chain (carrier log):

```
:30330 [guest] veridian-ldd guest: w25fz printk-mute rc=1
:31246 [guest] veridian-ldd guest: w25fz echo-off n/a
:32017 [guest] veridian-ldd guest: w25fz mounts=0
:32987 [guest] veridian-ldd guest: w25fx init pid=1 ppid=0
:34009 [guest] veridian-ldd guest: w25fx frk rc=374 pv=4369
:35381 [guest] veridian-ldd guest: w25fx cwr pid=374 ppid=1 ov=4369 cv=8738
:36828 [guest] veridian-ldd guest: w25fx exe pid=374 ppid=1 argc=3 aok=1 eok=1
:38039 [guest] veridian-ldd guest: w25fx wat rc=374 st=00005a00 ex=90
:38855 [guest] veridian-ldd guest: w25fx ech rc=-10
:39693 [guest] veridian-ldd guest: w25fx cow pv=4369
:41257 [guest] veridian-ldd guest: w25fx all frk=1 cwr=1 exe=1 wat=1 ech=1 cow=1 ok=1
```

Teardown census (same log):

```
:86694 [vmm_smoke] w25fx done: frk=1 cwr=1 exe=1 wat=1 ech=1 cow=1
:86705 [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

Verdict: FIXED -- the goal evidence is in the committed log:
fork with the child pid returned (`frk rc=374`), the child's
pre-exec COW write observed privately (`cwr ... ov=4369
cv=8738`), the second image running under the continuous pid
with argc/argv/envp verified byte-exact in-context (`exe pid=374
... aok=1 eok=1`), the parent reaping the exact decoded status
(`wat ... st=00005a00 ex=90`), the consumed-zombie negative wait
(`ech rc=-10`), the parent's canary surviving (`cow pv=4369`),
and the `w25fx done` census counting every stage.

## Scope

`tools/linux-guest/` persona (w25-fx-init.c + w25-fx-child.c +
pack script; the shared w25-proc-uart.h door is reused
byte-identical), `vmm_smoke/src/linux_leg.rs` census counters +
two counting arms + `w25fx done` print (test domain),
`kernel/logs/w25-fork-exec/` evidence + `.gitignore` negation,
`docs/tracku/W25_FORK_EXEC.md`, TRACK-U END row, sidecar
`kernel/logs/solo-integration/w25-fork-exec.cmd.txt`, host pins
`kernel/tests/r01a-host/src/r_w25_fork_exec.rs` (+ lib.rs x3
admits). Loader stage_span re-aimed: this lane's six census arms
+ `w25fx done` print grew the union ELF one PT_LOAD page -- the
loader's own denial line on this tree named it ("staging demand
137 exceeds declared span 3888..4024; denied"); re-measured at
120 PT_LOAD (97 + 12 + 11), demand 137 (16 stack + DDENV), so
the landed band is `limit: 4024 -> 4025` inside the same fence
headroom (4025..4096). ZERO kernel/src/shared bytes.
