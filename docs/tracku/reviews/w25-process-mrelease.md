# rev-w25-process-mrelease -- hostile independent review

Reviewed merge: `6ea32d958` ("Merge w25-process-mrelease into
wave1/integration"; parents `66cf1cbcd` + `e8fbe2a3d`; lane tip
`e8fbe2a3d` "carrier proof attempt 2"). Review cut AT the merge
tip, branch `rev/w25-process-mrelease`. Impl surfaces under
review: `tools/linux-guest/src/w25-process-mrelease-init.c` +
`w25-process-mrelease-uart.h` + `pack-w25-process-mrelease-
initramfs.sh`, the compact census graft in
`vmm_smoke/src/linux_leg.rs`, the frozen loader clause
`Re-aim (w25-process-mrelease, FEATURED re-measure)` on the
mega-line, `docs/tracku/W25_PROCESS_MRELEASE.md`, the
`kernel/logs/w25-process-mrelease/` evidence set, and the impl
pin `r_w25_process_mrelease.rs` (8 tests).

## VERDICT: REVISE -- 0C/2M/0m/2nn

Every substantive claim re-derived independently and holds:
the door family is real and live (nr 448 process_mrelease +
nr 434 pidfd_open on the committed Alpine bzImage), the wire
recount matches the ledger door-for-door, the census graft is
mechanically honest, the carrier log is genuine, the fence
band holds fence-exact on the merged tree, and pack
determinism reproduces byte-exact. The two M findings are
record-class: a falsified strace claim repeated on four
surfaces, and a host-dry-run evidence chain produced by an
uncommitted persona variant that no committed bytes can
reproduce. Neither breaks the merge's technical content --
the syscall surface, census, and fence claims are all true --
but the review gates they feed are not honest as recorded.

## Findings

### F-W25MRE-REV-1 (M) -- the "prm = 0 under strace" claim is falsified by the committed strace itself

The records claim the narrated FIFO+affinity cover sealed the
v2 trio under ptrace: "the dry-run strace's ptrace slop
measured exactly one loss (rel/dup -ESRCH) while the sealed
v2 trio landed prm=0" (TRACK-U impl row), "the sealed v2 trio
still lands process_mrelease(9,0) = 0 (prm)"
(host-probe.log ADDENDUM item 2), the same claim again in the
sidecar's DISCLOSURE 2 and the lane doc's cover narration.

The committed `dry-run.strace` records the opposite: at :320
`process_mrelease(9, 0) = -1 ESRCH` sits between the `k2l`
and `prm` mark writes -- that IS the prm measurement. Under
ptrace all three fused trios lose the kill->release window
(v1 rel=-ESRCH, v1 dup=-ESRCH, v2 prm=-ESRCH).

This review's own re-probe of the committed persona under the
same envelope reproduces rel=-3/dup=-3/prm=-3 (host-reprobe.
strace). The honest truth: the race-honest {0,-ESRCH}
machinery is genuine -- the wire carries real rcs and prm=0
does land un-straced (dry-run.out) and in-guest (carrier
prm rc=0). The defect is the run attribution: the records
assert a measurement the cited evidence refutes. This gloss
is what the dispatch quoted back as ground truth
("strace measured rel=-3 dup=-3 while prm=0").

FIXED state: all four record surfaces carry the honest table
-- strace loses all three trios, un-straced loses dup only,
guest lands all three -- with no "sealed v2 trio" claim.
(defect_F_w25mre_rev1_* pin asserts it; expected-red until
corr.)

### F-W25MRE-REV-2 (M) -- the committed host dry-run evidence was produced by an uncommitted persona variant

The committed `dry-run.strace` records the persona executing
`open("/tmp/w25mr-wire.out", O_WRONLY|O_CREAT|O_TRUNC) = 4`
followed by 40 `write(4, "<mark line>")` calls, each paired
with the failing `ioperm(0x3f8, 0x8, 1) = -1 EPERM`. That is
a mark-mirror build: marks went to fd 4, not COM1.

No committed source revision carries that code path --
checked 177c38204, eec43cde7, 77f1a6210, e8fbe2a3d, and the
merge tip 6ea32d958: every committed emit is `w25_com1_raw`
(ioperm + outb) only, which inside the documented userns
envelope returns early and emits nothing.

Reproduced on this box: the committed source rebuilt verbatim
(pack-script gcc recipe, byte-exact init sha 0f8d9e56..) and
run under `sudo -n unshare --fork --pid --mount-proc -Urn
./init` emits ZERO mark bytes while running the full door
walk to completion (committed-binary-reprobe.strace). The
committed `dry-run.out` is therefore not a stdout capture --
it is the mirror file renamed; the "host dry-run -> 34/34
marks" envelope in the sidecar is silently un-reproducible
from committed bytes.

The door ledger is still genuine: this review's strace of the
committed binary counts 12 process_mrelease + 4 pidfd_open
calls door-for-door identical to the committed strace, and
the documented dry-patch rebuild (sibling convention:
dup2(1,300) + w25_write(300)) reproduces all 34 marks ok=1
modulo volatiles (host-reprobe.out). The defect is
provenance + disclosure: sibling lanes document the dry
patch (w25-memfd-secret: "persona byte-identical except the
documented dry patch: w25_com1_raw writes to dup'd fd 300");
this lane's doc/sidecar/host-probe mention no variant at all.
(F-W25FV-REV-2 class.)

FIXED state: the variant mechanism is surfaced on a committed
surface (doc or sidecar names /tmp/w25mr-wire.out / the dry
patch) -- the records answer where the marks went.
(defect_F_w25mre_rev2_* pin asserts it; expected-red until
corr.)

### F-W25MRE-REV-3 (nn) -- the frozen loader clause records pre-rename literal names

The clause's "new .rodata literals 24B ("w25mr " + " pf=" +
"w25mr done:")" carries the pre-rename `w25mr` tag. The real
literals are `w25mre `/`w25mre done:` (verified in the merged
ELF via strings); the recorded names would sum 22B, the real
names 24B -- the clause's own 24B figure is correct only
under the names it does not record. Inert record drift: the
clause's substantive claims all verify on the merged tree
(union 189/208 sha 6482e280.., delta 0 vs parent, LOAD2
+24B exactly, band HELD fence-exact), and the clause
honestly labels its sha as the lane-frame measure (it never
claims "on this tree").

FIXED state: the clause window names the w25mre literals (or
otherwise stops recording "w25mr " as a new literal).

### F-W25MRE-REV-4 (nn) -- dangling cross-reference for the superseded attempt-1 carrier sha

The sidecar's CARRIER OUTCOME cites "the lane doc's
DISCLOSURE" as holding the superseded attempt-1 carrier log's
sha256; W25_PROCESS_MRELEASE.md's DISCLOSURE narrates the
stale-binary attempt but records no sha anywhere. A reader
cannot verify the attempt-1 artifact's identity. FIXED state:
one of the two surfaces records the sha (or the citation is
withdrawn).

## What re-derived clean (verified, not trusted)

- Merge identity and window: `6ea32d958` = 66cf1cbcd +
  e8fbe2a3d; `merge^1..merge` = 23 files, +187867/-2, all
  lane surfaces; zero production bytes beyond the sanctioned
  graft; no diff3/conflict residue.
- FEATURED union ELF, four-way rebuild (verbatim RUSTFLAGS,
  nightly-2026-09-02, per-tree target dirs): lane base
  c224467a2 189/208 sha 65bf9c78.. (clause's byte-exact claim
  TRUE); lane tip e8fbe2a3d 189/208 sha b4ddfe19.. (the
  clause's recorded union sha -- labeled lane-frame, honest);
  merge parent 66cf1cbcd 189/208 sha 74e18fe2..; merged tip
  6ea32d958 189/208 sha 6482e280.. -- DELTA 0 on the merged
  tree, LOAD2 .rodata +0x18=24B exactly, LOAD3 .data +0xc8
  ~200B (131B blob + 72B ctrs inside slack), band 3888..4096
  fence-exact HELD.
- Carrier wire: sha256 5794a78c.., 121,675 lines; 35 `w25mre `
  occurrences = 33 stage marks + all + all+, all singleton
  ok=1, zero `w25mre fail`; cnt ledger mr=11 pf=3 ch=2
  verbatim; `w25mre done:` :121667 strictly after
  `w25kp done:` :121666 with all-1 counters + ledger;
  `w25mr done:` all-zeros -- the w25mr->w25mre rename holds
  and the mremap cross-count mechanism is real
  (linux_leg.rs mremap census scans `w25mr ini `/`w25mr cnt `).
- Census graft: W25MRE_CTRS [AtomicU16;36] fn-scoped + packed
  131B stage blob on .data (33x3+32=131 exact) + single shared
  `w25mre_arm` prefix-scan (`p + 7` = the disclosed rest-slice
  fix) armed at both uart sites + `w25qc_dec_field` reuse +
  loop-driven done print ordered after w25kp's; the `all+`
  '+' suffix escapes the stage match as designed.
- Persona audit: 33 stages emit-after-check, single-writer
  COM1 discipline, fused-trio cover story mechanically
  honest, `w25mre fail` can never alias a stage; door calls
  exercised = 12 mrelease + 4 pidfd_open = the cnt ledger.
- Kernel truths: non-pidfd fd -> -EBADF (not -EINVAL); live
  victim -> -EINVAL (dying gate, not -EPERM); post-reap
  pidfd -> -ESRCH (two honest sources); no uid/ptrace creds
  check in the 5.15+ body; sched_setscheduler FIFO -EPERM
  under -Urn + setaffinity honored; setuid(65534) -EINVAL
  under the single uid_map (rld/v2u su=-22 uid=0 both in the
  committed dry-run and this review's re-probe). All
  reproduced on this box, envelope-identical.
- bzImage kallsyms re-parsed (gzip stream @16057,
  33,856,000B vmlinux): __x64_sys_process_mrelease,
  __x64_sys_pidfd_open, smaps_rollup, task_will_free_mem,
  oom_reap_task_mm all present -- live-family proof.
- Pack determinism: rebuild reproduces init sha 0f8d9e56..
  and cpio sha 2cfdec0f.. byte-exact.
- Firstness: zero `process_mrelease` call-sites outside the
  lane's files; pidfd_open's prior doors are bare mint legs.
- Bookkeeping: MODS/ROWS/END-decl/TRACK-U row/.gitignore
  negations all landed sorted/pair-adjacent; impl 8 pins
  verified against live bytes; paired suite attribution
  consistent (BASE 12235/1013, HEAD 12204/1052, head-only 39
  all integrator-owned, healed 0).

## Evidence

`kernel/logs/rev-w25-process-mrelease/`:
elf-remeasure.txt (four-way measure), host-reprobe.txt +
host-reprobe.out + host-reprobe.strace (documented-dry-patch
re-probe), committed-binary-reprobe.strace (the committed
binary's empty-emit run), kernel-semantics.txt, evidence-
slices.log, source-audit.log, paired-suite-{base,head}.log +
suite-comm.txt + failed-{base,head}.txt. Sidecar
`kernel/logs/solo-integration/rev-w25-process-mrelease.cmd.txt`.

## Closure plan (corr lane)

- F-1: reword the four surfaces to the measured truth --
  under ptrace all three trios lose (-ESRCH), un-straced
  rel/prm land + dup loses, guest lands all three; withdraw
  the "sealed v2 trio" attribution.
- F-2: disclose the dry-run mirror variant on the doc/sidecar
  (the /tmp/w25mr-wire.out build), or graft the documented
  sibling dry patch into the persona so the committed bytes
  reproduce the committed evidence.
- F-3: fix the clause's recorded literal names to the real
  `w25mre ` forms.
- F-4: record the attempt-1 carrier sha in the doc (or drop
  the citation).
