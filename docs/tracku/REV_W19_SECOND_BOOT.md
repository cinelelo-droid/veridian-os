# rev-w19-second-boot -- lane doc

Hostile independent review of `feat/w19-second-boot` (impl PR
#263, merged `f6dcccba187f63495f39f01022c77105aae0b051` into
`wave1/integration`). Every load-bearing claim was re-derived
from the committed artifacts -- the carrier log, the committed
`kernel/payloads/linux/bzImage`, the `vmm_smoke`/`init` diff,
and the merge pair -- never from the impl lane's narration.

## Verdict

**REVISE -- 0c/1M/2m/2n.**

The milestone claim itself is SOUND: the guest really does boot
to userspace a second AND a third time after two real
SYS_VM_RESET commits, and the two-wall root cause is
byte-exact provable from the committed payload. The charges are
all instrumentation/reporting defects: a dead page-walk
mechanism behind advertised forensics, a census field that
names a measurement it does not take, a boot-3 cycle claim that
omits the reset-door bound, and unmarked evidence provenance.

Report: `kernel/logs/rev-w19-second-boot/REVIEW-W19-SECOND-BOOT.md`
Evidence slices: `kernel/logs/rev-w19-second-boot/evidence-slices.log`
Pin file: `kernel/tests/r01a-host/src/r_rev_w19_second_boot.rs`
Sidecar: `kernel/logs/solo-integration/rev-w19-second-boot.cmd.txt`

## What re-derives SOUND

- `resets=2`: two req/commit pairs (@8326, @16668) with
  `[VM] SYS_VM_RESET gen=1`/`gen=2`; tail `reqs=2 triple=2
  commit=2 gen=2`. Door commits, not latches.
- Re-POST is real: `w19sb ram wiped=63007p` + `member
  restored=2521p` per commit; `Linux version 6.6.14-0-virt`
  banner x3; init (`PID: 1 Comm: init`) runs per boot.
- Userspace per boot, independent of the census: `cpl=3` exits
  at rip=0x401000 inside boot 2 (log 72185-72186) and boot 3
  (114056).
- Root cause byte-exact in `bzImage`: `0f 00 d8` (ltr eax,
  sel 0x20) at member+0xfd; `48 01 40 02` (add [rax+2], rax)
  at member+0x253 with `lea rax,[rip+0x9d8e0d]` at +0x24c
  yielding the pseudo-descriptor at member+0x9d9060
  (limit 0x2f, base 0x10; boot-2 recompute = 0x15B20D0);
  `48 cb` retfq at member+0x264; in-image TSS descriptor
  byte5=0x89 at member+0x9d9090. All inside member page 2521,
  covered by the pages-1..2521 snapshot restore.
- Delivery-fault cascade: code-carrying set {8,10..=14,17},
  SDM 26.2.1.3 paired-error semantics, 4/8/16-byte gate model
  under PE=0/PE=1/LMA, triple arms the reset door under
  `W17R_MAX_RESETS=2`, else `w19 bound: triple past reset
  door` + break.
- `scrubs=0`: honest AND vacuous -- zero vec==13 exits exist
  in the committed log; the arm armed but the restore removed
  its trigger.
- `domain_stack_pages=16` union comment: four bounds honestly
  attributed; reset-commit arithmetic verifies (0x8408 =
  33,800 B).
- Diff scope: merge pair = 9 files, zero kernel/src/shared/
  tools bytes.

## Findings

- **F-W19SB-REV-1 (M)** -- `w19sb_walk` (linux_leg.rs ~10155)
  indexes every level with the parent level's bits
  (`12 + lvl * 9`; the sibling `w19_dump_walk` uses
  `12 + 9*(level-1)`). Consequence in the committed log: zero
  `w19sb va=` resolutions, every `gdt@LIN>PHYS=` prints
  PHYS==LIN, and all walk-dependent fields are empty. The
  doc's resolved-linear->physical forensic claims never occur.
- **F-W19SB-REV-2 (m)** -- `stage=userspace` is a tautology:
  `w19sb_saw_hi && rip < 0x8000_0000` latches on any <2GiB
  post-commit exit (the re-entered stub qualifies), `saw_hi`
  is global monotone from boot 1, the stage never resets per
  commit, and no CPL/ring-3 discriminator exists.
- **F-W19SB-REV-3 (m)** -- doc/TRACK-U/sidecar claim boot 3
  ran "panic -> triple -> reset commit"; the log shows `w19
  bound: triple past reset door` at the `W17R_MAX_RESETS=2`
  cap -- no third req/commit. The bound is never named.
- **F-W19SB-REV-4 (n)** -- the doc's cited probe lines
  (`rip=0x100264`, `gdtr=0x15b20d0`, `rip=0x1422f8`) are
  uncommitted dev-run output (zero hits in the canonical log);
  the register-form-`ltr` byte-decode phrasing contradicts the
  code's own page-0-hole admission.
- **F-W19SB-REV-5 (n)** -- `staged head=`/`ltrsite=` print
  empty by construction (member page 0 refused);
  `tss@`/`stk=`/`retcs@` read linear addresses as GPA; the
  doc's zero-cover parenthetical names the kept authored spans
  rather than the wiped gaps.

## Lane shape

Read-only review lane: review doc + evidence slices + pin file
+ lane doc + sidecar + TRACK-U END row + lib.rs x3 admits +
`.gitignore` negation. Zero kernel/src/shared/tools/vmm_smoke/
init bytes.
