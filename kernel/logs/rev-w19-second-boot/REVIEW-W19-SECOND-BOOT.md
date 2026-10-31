# REVIEW -- w19-second-boot (hostile independent review)

- Lane reviewed: `feat/w19-second-boot`, impl PR #263, merged
  `f6dcccba187f63495f39f01022c77105aae0b051` into `wave1/integration`
  (parents `64bcf1513` + `13b9cdf54`).
- Review lane: `rev-w19-second-boot` on `rev/w19-second-boot`.
- Impl doc under review: `docs/tracku/W19_SECOND_BOOT.md`.
- Canonical artifact under review:
  `kernel/logs/w19-second-boot/carrier-release.host-smp1-m768.log`
  (130,277 lines).
- Impl pin file: `kernel/tests/r01a-host/src/r_w19_second_boot.rs`.
- Verdict: **REVISE -- 0c / 1M / 2m / 2n.**

Every load-bearing claim below was re-derived independently from the
committed artifacts -- the carrier log, the committed payload
`kernel/payloads/linux/bzImage`, the `vmm_smoke` diff, and the merge
pair -- never from the lane's own narration. Verbatim log lines,
payload bytes, and counts are in
`kernel/logs/rev-w19-second-boot/evidence-slices.log`; the per-test
assertions are `kernel/tests/r01a-host/src/r_rev_w19_second_boot.rs`.

## A. What re-derives SOUND

### A-1. `resets=2` -- two real SYS_VM_RESET commits, not door latches

Per-boot, verbatim and in order:

- boot 1: `w19 dlvry v=0xe -> triple` (46395) -> `w17r reset req
  triple @exits=8326` (46396) -> `[VM] SYS_VM_RESET gen=1 ...` ->
  `w17r reset commit n=1 @exits=8326 gen=1` (46399).
- boot 2: `w19 dlvry v=0xe -> triple` (88381) -> `w17r reset req
  triple @exits=16668` (88382) -> `[VM] SYS_VM_RESET gen=2 ...` ->
  `w17r reset commit n=2 @exits=16668 gen=2` (88385).
- tail: `w17r done: reqs=2 kbd=0 cf9=0 triple=2 commit=2 ... gen=2`
  (130266); `w19sb done: resets=2 stage=userspace exits=25003
  scrubs=0` (130267).

The `resets` field is counted at commit time (`w17r_commit`), the
[HYP]/[VM] reset lines exist once per commit, and `gen` increments
1 -> 2. Not a door-latch artifact: `reqs=2`, `triple=2`,
`commit=2` pair cleanly. SOUND.

### A-2. Both post-reset boots genuinely re-run the boot path (re-POST)

The guest is not resumed mid-boot -- guest RAM is wiped and the
image re-staged, and the log proves the boot path re-ran three
times:

- `Linux version 6.6.14-0-virt` banner x3 (7240 / 49101 / 91066) --
  decompression + console re-init each time.
- Per commit: `w17r re-authored: flat-32 entry` + `w19sb ram
  wiped=63007p` + `w19sb member restored=2521p` -- the rambo wipe
  covers the non-authored spans (~246 MiB in 1 MiB flat-window
  chunks) and the snapshot restores member pages 1..2521 (page 0
  is the cptr hole, honestly excluded).
- `PID: 1 Comm: init` appears once per boot in the panic register
  dumps (32102 / 74092 / 115953) -- init was the running process
  each time.
- Ring-3 execution per boot: `cpl=3` user-band exits at
  rip=0x401000 (boot 2: 72185-72186; boot 3: 114056; boot 1:
  30199-30200). `w15 done: ... user_exits=9 init_exits=3
  first_rip=0x401000` corroborates.

SOUND, and honestly named: the doc's "guest RAM survives the reset
door; silicon's warm reset re-POSTs it" contract matches the code
(wipe covers `con::zero_runs(&plan)` spans; member restored from a
pre-entry snapshot staged into grant frames).

### A-3. Root cause re-derives BYTE-EXACT from the committed payload

The doc's two-wall story is provable from
`kernel/payloads/linux/bzImage` alone (protected-mode member =
file[0x3c00..] after the 29 setup sectors):

- member+0xfd: `0f 00 d8` = `ltr eax`, preceded by
  `b8 20 00 00 00` = `mov eax,0x20` -- the claimed `ltr` on
  selector 0x20 (boot-1 wall, `startup_32+0xfd`).
- member+0x9d9090 (GDT[4] at the relocated base): descriptor
  byte5 = `0x89` = present, system, available-32-bit-TSS --
  exactly the doc's "byte5 0x89 -> 0x8B" busy-bit story (boot 1's
  LTR sets it; boot 2's identical LTR #GPs on busy).
- member+0x24c: `48 8d 05 0d 8e 9d 00` =
  `lea rax,[rip+0x9d8e0d]` -> rax = 0x100253 + 0x9d8e0d =
  0xAD9060 (the pseudo-descriptor address).
- member+0x9d9060: stored pseudo-descriptor bytes
  `2f 00 | 10 00 00 00 00 00 00 00` -- limit 0x2f, base 0x10.
- member+0x253: `48 01 40 02` = `add [rax+2], rax` -- the
  self-relocating add. Boot 1: base = 0x10 + 0xAD9060 =
  0xAD9070; boot 2 on the dirty operand: base = 0xAD9070 +
  0xAD9060 = 0x15B20D0 -- the doc's exact figures.
- member+0x257: `0f 01 10` = `lgdt [rax]`; member+0x25a:
  `6a 10` = `push 0x10`; member+0x264: `48 cb` = `retfq` --
  the far return to CS=0x10 that fetches a descriptor through
  the garbage gdtr (boot-2 wall, `startup_32+0x264`).

Both dirty bytes live inside member page 2521 (offsets
0x9d9060/0x9d9070/0x9d9090), i.e. inside the pages 1..2521 the
snapshot restores -- the fix's coverage matches the walls'
locations. SOUND (provenance nit in F-W19SB-REV-4 below).

### A-4. Delivery-fault cascade semantics -- sound x86 model

`w19_deliver_verdict` (linux_leg.rs ~1296-1403) re-derives: sregs
unreadable -> Inject; `efer & 0x400` (LMA) -> Inject (correct:
the whole cascade is a real-mode/PE=0 model; under long mode the
hardware raises the delivery fault internally, so the model
reflects); the carry() pairing
`!code_carrying(v) || (v == vec && err_code.is_some()) == pe`
matches SDM 26.2.1.3 bit-11 semantics (code-carrying set
{8,10..=14,17}); vec==8 -> Inject(8)/BoundDoor/Triple; otherwise
fault_vec = {BeyondLimit->13, Unmapped->14, NotPresent->11} with
the BeyondLimit/Unmapped/NotPresent gates read off the
guest's own IDTR (4-byte IVT gates under PE=0, 8-byte under PE=1,
16 under LMA; `off + gate_size - 1 > idt_limit` -> BeyondLimit).
Escalation chain: vec delivery faults -> BoundDoor on vec8/#DF ->
if #DF's own delivery faults -> Triple. Triple arms the reset
door (`w17r_reqs += 1`, pending) only while `w17r_commit <
W17R_MAX_RESETS` (=2); past it, `w19 bound: triple past reset
door` + break. SOUND -- the model neither short-circuits a legal
#DF hop nor invents a door silicon lacks.

### A-5. `scrubs=0` -- honest, and vacuous by the fix's own success

The LTR scrub arm (`w19sb_ltr_scrub`) is real code gated
`w17r_commit != 0 && vec8 == 13 && scrubs < 8`: RAX's low-16
selector must be GDT-indexed (`sel>=8, sel&7==0`), within GDTR
limit, and the descriptor at `gdtr+(sel&!7)` must be a system
descriptor type 0xB/0x3 (busy TSS) before byte5 bit1 is cleared.
In the committed run **zero** `vec==13` exits exist at all (grep
count 0; the only exception vector seen is 0xe, x25) -- the
snapshot restore removes the busy descriptors before boot 2's
`ltr` ever executes, so the arm correctly never fires. `scrubs=0`
is an honest measurement ("defense-in-depth retained; may never
fire post-restore"), though it is also vacuous: the committed log
contains no evidence the arm *could* have fired. SOUND as claimed,
flagged as a coverage note inside F-W19SB-REV-5.

### A-6. `domain_stack_pages=16` union comment -- honest per-lane
attribution at tip

At tip, `init/src/loader.rs` (~line 2102) carries
`domain_stack_pages = 16` with the four-bounds doc block:
w14-userfault 19,448 B -> 8; w19-reset-stack-underrun 33,800 B
live at the faulting call (rsp 0x7ffffffe7bf8 vs 8-page floor
0x7ffffffe8000 -- 0x8408 = 33,800 arithmetic verified) -> 16;
w19-second-boot's own measured ~0x440 over the 8-page floor
(honestly subsumed by 16); w19-rng-bind's storm bound (sp
0x7ffffffe7fc0 -- "one page below" is the rng-bind lane's own
loose wording for a 64-byte overhang, not this lane's). The arm
was already 16 at the impl merge (the underrun lane's fix); the
impl lane's own diff adds only its bound comment plus the
stage_span re-aim 3998 -> 4001 for the union ELF (demand 113 =
96 PT_LOAD + 16 stack + DDENV, inside fence 4001..4096) -- each
lane's measured bound is attributed to its own lane. SOUND.
(Pre-existing nit, integrator-owned: the underrun bound's own
"~3.6 KiB below the floor" parenthetical overstates the 0x408 =
~1.0 KiB figure; not this lane's authored text.)

### A-7. Diff scope -- zero production bytes outside the whitelist

Merge `f6dcccba1` file list (verbatim): `.gitignore`,
`TRACK-U-NATIVE-USERLAND.md`, `docs/tracku/W19_SECOND_BOOT.md`,
`init/src/loader.rs`, `kernel/logs/solo-integration/
w19-second-boot.cmd.txt`, `kernel/logs/w19-second-boot/
carrier-release.host-smp1-m768.log`, `kernel/tests/r01a-host/src/
lib.rs`, `kernel/tests/r01a-host/src/r_w19_second_boot.rs`,
`vmm_smoke/src/linux_leg.rs`. Zero `kernel/src/`, `shared/`,
`tools/` bytes. SOUND.

## B. Findings

### F-W19SB-REV-1 (M) -- `w19sb_walk` page-table walk indexes every
level with the PARENT level's bits; all linear->physical forensics
are dead

`w19sb_walk` (linux_leg.rs 10155-10178) computes each level's
index as `((va >> (12 + lvl * 9)) & 0x1FF) * 8` with
`lvl` iterating 4..=1 -- level `lvl` of the walk indexes the table
with the *parent* level's index bits (correct form is
`12 + 9 * (lvl - 1)`, exactly what the lane's own sibling
`w19_dump_walk` uses at line 1418). Every level is off by 9 bits:
PML4 reads bits[56:48] instead of [47:39], PDPT reads [47:39]
instead of [38:30], PD reads [38:30] instead of [29:21], PT reads
[29:21] instead of [20:12].

Consequence, verbatim from the committed log: **zero** `w19sb va=`
resolution lines in 130,277 lines; every `w19sb gdt@LIN>PHYS=`
prints PHYS==LIN (the `if r != 0` fallback), and every
walk-dependent byte dump (`gdt@...=`, `retcs@...>...=`) prints
empty. The doc's "Forensics added" section claims the probe
"resolves linear->physical through the guest's own page tables
via w19sb_walk" and prints fault bytes, GDTR, and pushed-cs
descriptors -- none of that ever happens in the committed
artifact. The mechanism is wrong (real arithmetic defect), and the
documented capability it backs is dead. Only the milestone claims
don't depend on it, which is why this is not C.

Corrected state: the walk indexes `12 + 9*(lvl-1)` per level (or
equivalent), and the doc's forensic claims are true of the
committed log (or re-scoped to what actually prints).

### F-W19SB-REV-2 (m) -- `stage=userspace` is a tautology: the latch
fires on any post-commit rip < 2 GiB, carries `saw_hi` from boot 1,
and never resets per boot

The stage machinery (linux_leg.rs 5964-65, 6346-6378):
`w19sb_stage`/`w19sb_saw_hi` are declared once before the exit
loop, are monotone-max (`stage < X` guards), and are **never**
reset at a reset commit (contrast sibling `w15_kernel_hi`, reset
per commit at line 6180). The userspace latch is
`w19sb_saw_hi && w15_rip < 0x8000_0000` -- a 2 GiB ceiling that
admits the authored entry stub (~0x9xxxx), member text
(<16 MiB), decompressed text, and every other low-rip band, with
**no** CPL/CS check anywhere. Boot 1's kernel-hi exits set
`saw_hi`; the first post-commit exit at any rip < 2 GiB (which is
the re-entered stub itself) latches `userspace` before a single
ring-3 exit exists. `stage=userspace` in the done line is thus
guaranteed by construction and carries zero per-boot ring-3
information; it also cannot attribute the stage to boot 2 vs
boot 3.

The milestone itself survives independent re-derivation (A-2:
`cpl=3` at rip=0x401000 inside boot 2 AND boot 3, `PID: 1 Comm:
init` x3) -- hence m, not M. But the named census claims a
measurement it does not make.

Corrected state: the latch requires a ring-3 discriminator (cs
selector 0x33 / cpl==3 / a user rip band), or the census field is
renamed to what it measures (e.g. "post-hi low rip"); per-boot
attribution if the doc keeps claiming boot-3 userspace from it.

### F-W19SB-REV-3 (m) -- boot 3's "panic -> triple -> reset commit"
cycle is overstated: the third triple hits `w19 bound: triple past
reset door`, no third commit exists

The impl doc, TRACK-U row, and sidecar each claim boots 2 AND 3
ran "the full cycle ... SysRq-C panic -> triple -> reset commit".
The committed log shows boot 3's third triple at 130241 followed
immediately by `[vmm_smoke] w19 bound: triple past reset door`
(130242) -- `w17r_commit < W17R_MAX_RESETS` (2) fails, so the arm
prints the bound and `break`s. There is no `w17r reset req` or
`commit n=3` for boot 3; `reqs=2 commit=2` is exactly right in the
tail. The door bound is the designed end-state -- and it is never
named anywhere in the lane's doc, row, or sidecar; the Evidence
block skips boot 3's panic/triple entirely. The cycle *through*
the bound is real (panic -> triple -> bound -> teardown); the
"-> reset commit" half of boot 3's claimed cycle is not.

Corrected state: doc/TRACK-U/sidecar name the bound for boot 3
(`triple past reset door` at `w17r_commit == 2`) instead of a
third reset commit.

### F-W19SB-REV-4 (n) -- the doc's cited forensic evidence is
uncommitted; the `ltr` byte-decode phrasing contradicts the code's
own admission

The doc cites `w19sb probe rip=0x100264 ... gdtr=0x15b20d0` (the
wall-2 evidence) and `rip=0x1422f8` (stage-2 evidence) -- **zero**
hits for `0x100264`, `0x15b20d0`, or `1422f8` anywhere in the
committed log. Those are dev-run artifacts: in the committed
(fixed) run the walls never occur, so the cited lines cannot exist
in it -- but the doc does not mark them uncommitted. Meanwhile the
doc/comment claim the scrub gate decodes "faulting bytes are
register-form `ltr`" -- the code itself admits no byte decode is
possible (member page 0 is the cptr hole; `w19sb_gread` refuses
it), and the impl pin header says the same ("the selector +
descriptor signature is the gate"). Mechanism verified
independently (A-3) -- this is a provenance/phrasing honesty fix,
not a truth failure.

### F-W19SB-REV-5 (n) -- dead probe fields beyond the walk; doc's
`zero_runs` span list names the complement

- `w19sb staged head=` / `ltrsite=` print unconditionally empty at
  every commit (both reads are member page 0, which `w19sb_gread`
  refuses by design) -- the print can never carry data.
- `tss@`, `stk=`, `retcs@` treat LINEAR addresses (gdtr, rsp) as
  guest-physical for their byte reads; with the walk dead, every
  such field prints empty in the committed log (8/8 probes).
- `w19sb va=` / `code=` never print at all.
- The doc's wipe-coverage parenthetical lists "zpage, gdt, acpi
  band, kernel tail, initrd span" as what gets zeroed;
  `con::zero_runs(&plan)` actually returns the *complement* --
  the gaps BETWEEN the authored spans ([0,ZPAGE),
  [GDT+4K,ACPI), [ACPI+4K,ACPI_BAND_END), [kernel_end,initrd_gpa),
  [initrd staged end, ram_size)). The covered set is correct in
  the code; the doc's list names the excluded regions.

## C. Re-derivation summary (claim -> evidence)

| Claim | Verdict | Independent evidence |
|---|---|---|
| resets=2 are real commits | SOUND | req/commit pairs @8326/@16668, SYS_VM_RESET gen=1,2, tail census |
| boots 2/3 reach userspace | SOUND (not via the census) | `cpl=3`@0x401000 in boot 2 AND 3; PID:1 init x3; banner x3 |
| stage=userspace measures it | FALSE metric | latch = saw_hi(global) && rip<2GiB; fires on entry stub |
| delivery cascade semantics | SOUND | SDM 26.2.1.3 pairing, gate-size model, triple->door bound |
| scrubs=0 | SOUND (vacuous) | zero vec==13 in the whole log; arm armed but untriggered |
| re-POST re-runs boot path | SOUND | banner/verify_cpu/init recur per boot; wipe+restore prints |
| root cause (2 walls) | SOUND | bzImage bytes at +0xfd/+0x253/+0x264/+0x9d9060/+0x9d9090 |
| forensic probes resolve | FALSE capability | 0 `w19sb va=`; PHYS==LIN everywhere; walk idx off by level |
| boot 3 -> reset commit | FALSE prose | `triple past reset door` bound at 130242; no commit n=3 |
| domain_stack_pages=16 | SOUND | 33,800 B arithmetic verified; per-lane attribution honest |
| diff scope | SOUND | 9 files; zero kernel/src/shared/tools bytes |

## D. Verdict

**REVISE -- 0c/0M->1M/2m/2n** (0 critical, 1 major, 2 minor, 2
notes). The milestone's headline -- second AND third boots reach
userspace after SYS_VM_RESET commits -- re-derives SOUND from
committed evidence, and the root-cause story is byte-exact. The
charges are all in the instrumentation/reporting layer: a dead
page-walk mechanism behind advertised forensics, a census field
that names a measurement it does not take, a boot-3 cycle claim
that omits the reset-door bound, and evidence provenance the doc
never marks.

Defect pins (expected-red until corr; they assert the corrected
state, not the defect): `defect_M_w19sb_rev1_walk_index_level`,
`defect_m_w19sb_rev2_userspace_latch_semantics`,
`defect_m_w19sb_rev3_boot3_bound_unnamed`,
`defect_n_w19sb_rev4_evidence_provenance`,
`defect_n_w19sb_rev5_dead_probe_fields`.

Supporting artifacts:
- `kernel/logs/rev-w19-second-boot/evidence-slices.log` --
  verbatim log lines, payload hex dumps, and counts.
- `kernel/tests/r01a-host/src/r_rev_w19_second_boot.rs` -- the
  pin file (re-derivations + defect pins + bookkeeping).
- `docs/tracku/REV_W19_SECOND_BOOT.md` -- the lane doc.
- `kernel/logs/solo-integration/rev-w19-second-boot.cmd.txt` --
  the lane sidecar (scope, gates, expected-red classification).

## Corrective addendum (corr-w19-second-boot)

All five findings are addressed on `corr/w19-second-boot`
(branched off the wave1/integration tip carrying this
review's merge, 3f32e35fa). Finding text above is unchanged;
each row names where the correction landed. corr
(w19-second-boot): the production fix is vmm_smoke-only --
the walk indexing, the stage latch, and the linear-addressed
probe reads -- plus doc/evidence honesty on the impl lane's
own doc + sidecar + TRACK-U row. A corrective carrier re-run
is committed at
`kernel/logs/corr-w19-second-boot/carrier-release.host-smp1-m768.log`;
zero edits to the review pin file.

| id | status | closure |
| --- | --- | --- |
| F-W19SB-REV-1 | CLOSED | `w19sb_walk` in `vmm_smoke/src/linux_leg.rs` now indexes each level with its own index bits (`12 + 9 * (lvl - 1)` -- the same form the sibling `w19_dump_walk` uses); the committed corrective carrier log carries real `w19sb va=` resolutions and `gdt@LIN>PHYS=` lines that print the resolved GPA where the reviewed log's every line was the identity fallback. The doc's Forensics section now documents which fields resolve and cites the corr log. |
| F-W19SB-REV-2 | CLOSED | the `stage=userspace` latch now requires ring-3 evidence on the sampled exit -- `cs RPL == 3` read live via `VCPU_SREG_CS_SEL` -- instead of a bare `< 0x8000_0000` rip after the global `saw_hi`; the doc names the stage field a monotone post-commit maximum and attributes per-boot ring-3 reach to the `cpl=3` exits. |
| F-W19SB-REV-3 | CLOSED | `docs/tracku/W19_SECOND_BOOT.md`, `kernel/logs/solo-integration/w19-second-boot.cmd.txt`, and the `| w19-second-boot |` TRACK-U row all name boot 3's end-state: `w19 bound: triple past reset door` at `w17r_commit == W17R_MAX_RESETS` (2) -- no third reset commit exists by design; the prior "panic -> triple -> reset commit" phrasing is gone. |
| F-W19SB-REV-4 | CLOSED | the doc's provenance paragraph now marks the cited probe lines (`rip=0x100264`, `gdtr=0x15b20d0`, `rip=0x1422f8`) uncommitted dev-run output -- verified absent from the canonical log (0 hits each) -- and restates the ltr-scrub gate as the selector + descriptor signature it actually checks (no byte decode through the member page-0 hole). |
| F-W19SB-REV-5 | CLOSED | the doc now names `staged head=`/`ltrsite=`/`page0=` empty by construction (member page 0 is refused by `w19sb_gread`, so those prints can never carry bytes) and the `zero_runs` list names the wiped complement of the authored spans rather than the spans themselves; the formerly linear-as-GPA reads `tss@`, `stk@`, and `ripb@` now resolve through the fixed `w19sb_walk` before dereferencing (visible as `tss@<lin>><gpa>=`, `stk@<rsp>><gpa>=`, `ripb@<gpa>=` in the corr log). |

Defect pins: `defect_M_w19sb_rev1_walk_index_level`,
`defect_m_w19sb_rev2_userspace_latch_semantics`,
`defect_m_w19sb_rev3_boot3_bound_unnamed`,
`defect_n_w19sb_rev4_evidence_provenance`, and
`defect_n_w19sb_rev5_dead_probe_fields` assert the corrected
state and flip green on this branch with zero edits to
`r_rev_w19_second_boot.rs`. Addendum edits are marked
`corr (w19-second-boot):`.
