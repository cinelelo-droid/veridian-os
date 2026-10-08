# REVIEW -- w25-memfd-secret (rev-w25-memfd-secret)

Hostile independent review of the merged `feat/w25-memfd-secret`
lane: merge `173f3b50e` ("Merge w25-memfd-secret into
wave1/integration", Merge: `3eb23469d` + `ef6a6314b`; lane tip
`ef6a6314b` "w25-memfd-secret: healed fence + carrier green +
gate tails"). Reviewed tree: `rev/w25-memfd-secret` cut at the
merge tip itself, which is the wave1/integration tip. Every claim
below was re-derived from committed bytes and fresh builds/runs --
none of the lane's recorded numbers were trusted.

**VERDICT: REVISE -- 1C/3m/2nn.** The wire itself is honest
(34/34 singleton marks, all `ok=1`, the cnt ledger
`ms=7 mm=3 ft=3 ch=3` matches this review's own unfiltered
host re-run door-for-door), the syscall truth table is accurate
everywhere it was measured, firstness holds, the pack is
deterministic, kallsyms proves the live secretmem family in the
committed bzImage, abi-freeze passes, and the impl's own 8 pins
are honest. What fails: (a) the loader clause's "FEATURED union
re-measured on this tree" is the LANE-TIP build transposed onto
the merge -- the committed tip's true demand is 211, three pages
past the armed 3888..4096 band, so the vmm_smoke domain spawn is
refused at boot (the breach is inherited from the fv merge; the
ms graft added zero pages but recorded a falsified union
measure that masks it); (b) the ROWS admit seats
`| w25-memfd-secret |` inside the memfd-seal impl->rev->corr
trio; (c) MAP_PRIVATE's -EINVAL verdict is claimed on four
record surfaces but never measured in committed evidence;
(d) the "22B" .rodata pooling figure does not reproduce.

## Re-derived TRUE (the lane's substantive claims all hold)

- **Merge identity + window.** `173f3b50e` is a two-parent
  merge of `3eb23469d` (the w25-futex-waitv union tip) and
  `ef6a6314b` (the lane tip). The lane side lands persona +
  pack + leg census arms + evidence + pins + docs +
  bookkeeping + the loader clause -- zero
  kernel/src/shared/libveridian/pm bytes.
- **Carrier wire, recomputed.** Committed
  `carrier-release.host-smp1-m768.log` sha256
  `9b62f3e93368ba816dd305093b52f9a63f0c067857676d476d9dac261e6bcea7`,
  115,522 lines; every one of the 34 `w25ms` stage marks appears
  exactly once with `ok=1`; `w25ms done:` at :115512 sits
  strictly after `w25kp done:` :115511; the `cnt` mark's ledger
  reads `ms=7 mm=3 ft=3 ch=3`; the `all` mark lists the 33
  stage names in wire order with ok=1.
- **Persona re-run, host side.** The committed `init.c` was
  rebuilt on this box with the documented dry patch
  (`w25_com1_raw` -> `dup2(1,300)` once + `w25_write(300,...)`)
  and run under `sudo -n unshare -Ur --fork --pid --mount-proc`
  straced end-to-end on 6.8.0-1061-aws: all 34 marks emit
  `ok=1` byte-identical to `dry-run.out` modulo pid/va/ino/di
  volatiles (each run gets fresh inode numbers -- by design).
- **Syscall truth.** Every verdict re-verified against the
  committed strace + this review's unfiltered re-run + direct
  syscall probes: nr 447 creates the secretmem fd; every
  nonzero flag word is -EINVAL (MFD_SECRET_EXCLUSIVE was
  removed upstream in v6.6, MFD_CLOEXEC never valid on this
  door); fstat lands 0100600 / nlink 1 / size 0; seals and
  fsync -EINVAL; lseek/pread/pwrite -ESPIPE; fallocate
  -EOPNOTSUPP raw (glibc's posix_fallocate hides it in a pwrite
  fallback); ftruncate is set-once; MAP_PRIVATE mmap answers
  -EINVAL (independently measured; see F-3), MAP_SHARED
  required, size-0 map legal, past-i_size fault SIGBUS
  (BUS_ADRERR, child killed); mprotect +X -EACCES via
  path_noexec on the 0600 inode; MADV_DONTNEED -EINVAL;
  `/secretmem (deleted)` marker in maps; fork inherits the
  secret VMA and the child's own MAP_SHARED mmap of the
  inherited fd lands the SAME folio (b=0x99 -> 0x42 read-back).
- **bzImage kallsyms.** `kernel/payloads/linux/bzImage` gzip
  stream at byte offset 16057 -> 33,856,000-byte vmlinux
  carrying `__x64_sys_memfd_secret`, `sys_enter_memfd_secret`,
  `secretmem_fault`, `secretmem_mmap`, `secretmem_setattr`,
  `secretmem_release`, `vma_is_secretmem`, `secretmem.enable`;
  `Linux version 6.6.14-0-virt` -- the wire records the LIVE
  family, "KERNEL CONFIG DELTA = NONE" holds.
- **Census graft.** `W25MS_CTRS [AtomicU16;38]` fn-scoped +
  `W25MS_STAGES [u8;135]` .data blob + ONE shared `w25ms_arm`
  prefix-scan called bare at both uart sites +
  `w25qc_dec_field` reuse (no lane-local twin) + loop-driven
  `w25ms done:` print strictly after w25kp's -- all verified
  at the merged tip.
- **Pack determinism + impl pins.** The newc pack is the
  documented 13-field form; the impl pin module is 8/8 green
  on the merged tree.

## FINDINGS

### F-W25MS-REV-1 (C) -- union-ELF clause records the lane tip's measure; the merged tree breaches the fence by 3

`init/src/loader.rs:2837`'s tail clause "Re-aim
(w25-memfd-secret, FEATURED re-measure)" records:

> FEATURED union ELF re-measured on this tree: 189 PT_LOAD
> (161+17+11) = demand 208, sha256
> `ca59466b2e3d54dec8a90bc5adb4f7deca221888bf8080c0f5e3789f08a108b8`,
> band HELD fence-exact.

This review rebuilt the FEATURED union ELF four ways (verbatim
RUSTFLAGS recipe from `kernel/logs/rev-w25-pkeys/
elf-remeasure.txt`, `cargo build -p vmm_smoke --target
x86_64-unknown-none --release --features w22-virtio-console`,
per-tree isolated target dirs):

| tree | sha256 | PT_LOAD | demand |
| --- | --- | --- | --- |
| diet base `c224467a2` | `65bf9c78..` | 189 (161+17+11) | 208 |
| fv merge `3eb23469d` (first parent) | `98246861..` | 192 (162+18+12) | 211 |
| ms lane tip `ef6a6314b` | `ca59466b..` | 189 (161+17+11) | 208 |
| **merged tip `173f3b50e`** | **`0f0f9445..`** | **192 (162+18+12)** | **211** |

The clause's recorded sha reproduces byte-exact -- on the LANE
TIP, not on the merged tree it claims to measure. The merged
tip's true FEATURED demand is 211, and the armed span
`{ base: 3888, limit: 4096 }` = 208 slots cannot stage it:
`stage_demand_fits` prints "staging demand 211 exceeds declared
span 3888..4096; denied" and refuses the vmm_smoke domain spawn
at boot on the committed tree.

Attribution: the breach is INHERITED, not caused by this lane's
graft. The fv merge `3eb23469d` (= diet `c224467a2` + fv lane
tip `9e97529b3`, nothing else on the integration side) already
measures 192/211 -- the fv graft alone spilled LOAD1/2/3 by one
page each (+8B over on LOAD2, +16B on LOAD3). The ms union then
added ZERO pages (identical 192 PT_LOAD; only within-page drift:
LOAD2 +0x20, LOAD3 +0xd8). What the ms clause gets wrong is the
record: "re-measured on this tree" was in fact the rebased
lane-tip measure (the TRACK-U row honestly scopes its copy to
"on the rebased tip"), transposed onto the merged tree -- the
F-W25AT-REV-3 provenance class landing on top of the
F-W25PK-REV-1 breach class.

FIXED state (defect_F_w25ms_rev1_union_clause_transposed): the
clause records the true merged-tip measure AND the armed span
stages it -- either a re-aim that fits 211 inside the 4096
fence (base 3888 -> 3885) or a third diet that brings demand
back under 208 with matching literals re-measured on the merge
tree.

### F-W25MS-REV-2 (m) -- `| w25-memfd-secret |` seated inside the memfd-seal impl->rev->corr trio

`kernel/tests/r01a-host/src/lib.rs` ROWS :13659 puts
`| w25-memfd-secret |` between `| w25-memfd-seal |` (:13658)
and `| w25-memfd-seal-rev |` (:13660) -- inside the
impl->rev->corr block of a foreign family. This is exactly the
F-W25MP-REV-3 class (the mempolicy impl row was re-seated OUT
of this same trio for this reason; the corr row at :13663 even
carries the explanatory comment). The sorted family seat is
after the complete seal trio: `| corr-w25-memfd-seal |`
(:13661) -> `| w25-memfd-secret |` family block ->
`| w25-mempolicy |` (:13662). This review's own
`| w25-memfd-secret-rev |` admit is pair-adjacent to the impl
row and shares the mis-seat; corr re-seats the pair together.

### F-W25MS-REV-3 (m) -- MAP_PRIVATE `-EINVAL` claimed on four surfaces, never measured

"mmap REQUIRES MAP_SHARED (MAP_PRIVATE answers -EINVAL)"
appears in `w25-memfd-secret-uart.h:36` and `init.c:469`;
the doc intro claims "the only way in is mmap MAP_SHARED"; the
TRACK-U row claims "EVERY verdict host-probed ... mmap
MAP_PRIVATE -EINVAL / MAP_SHARED required". Yet:
`host-probe.log` contains no MAP_PRIVATE measurement; no
persona stage attempts MAP_PRIVATE against the secretmem fd
(the uart.h `W25MS_MAP_PRIVATE` constant is defined but never
exercised); every MAP_PRIVATE mmap in the committed
`dry-run.strace` is the loader's own ELF mapping on fd 3
BEFORE `memfd_secret` reuses that fd slot.

The verdict itself is TRUE: this review's own host probe
measured `mmap(secret_fd, MAP_PRIVATE)` = `-EINVAL` on the same
6.8.0-1061-aws (`evidence-slices.log`). What is missing is the
committed measurement the "every verdict host-probed" claim
implies. FIXED: a committed evidence file records the
MAP_PRIVATE-vs-secretmem verdict (or the four surfaces stop
claiming it).

### F-W25MS-REV-4 (m) -- the "22B" .rodata pooling figure does not reproduce

`W25_MEMFD_SECRET.md`'s fence disclosure and the impl pin
header both record "the new .rodata was held to 22B by literal
pooling". Measured byte-wise on the two real trees: the
`.rodata` section is 0x10fe0 (69,600B) at diet base `c224467a2`
and exactly 0x11000 (69,632B) at the lane tip `ef6a6314b` --
a +32B delta. The identifiable new string literals sum ~19B
(`w25ms ` 6 + ` ms=` 4 + ` ft=` 4 + `done` 4 + `:` 1); the
remainder is pointer-table/relocation drift from the graft's
own code. Neither figure is 22. The substantive claim is TRUE
-- the graft fit the documented ~32B LOAD2 slack with zero
bytes to spare and did not spill the 17-page boundary on the
lane tip; only the pinned number is wrong.

### F-W25MS-REV-5 (nn) -- the committed strace envelope never sees the stat family

`dry-run.strace` filters to an envelope that includes
`newfstatat` (nr 262) but the persona calls raw `fstat` (nr
5): zero persona stat calls appear in the committed trace.
The `fst` (0100600/nl=1), `szn` (sz=4660), `cl2` (-EBADF) and
`dbl` (fresh inode) verdicts therefore stand only on
`dry-run.out`'s printed values -- the "strace ledger matches
the cnt mark door-for-door" claim covers only the ms/mm/ft/ch
doors it counts (which do match). This review's unfiltered
re-run shows the raw `fstat(3, {st_mode=S_IFREG|0600, ...})`
lines the committed envelope dropped. Envelope-scope note;
not a falsification.

### F-W25MS-REV-6 (nn) -- evidence-vintage nits

- The committed carrier log predates the fv union: no
  `w25fv done:` line exists in it, so the census-tail ordering
  it proves is `w25kp done:` -> `w25ms done:` (the doc/pin
  prose honestly says "after w25kp's" and the merged-tree
  placement claim -- "strictly after w25fv's" on the merged
  source -- is about the leg text, which does sit after the
  fv graft's print block).
- The sidecar's `sudo -n unshare -Urn` shorthand glosses the
  envelope the wire actually needs: bare `-Urn` leaves the
  persona on host pids (`ini` checks `pid=1 ppid=0`, fails
  ok=0, and parks) and without mount privileges; the committed
  `dry-run.out` records `ini pid=1 ppid=0` so the real envelope
  also carried `--fork --pid` and `--mount-proc` (or
  equivalent) -- which is what this review's re-run used.
- `.gitignore` admits `!kernel/logs/w25-memfd-secret/**/*.
  {log,txt}` but the committed `dry-run.strace` rides a third
  extension; nothing matched an ignore rule so it committed
  anyway -- convention nit only.

## Record-surface summary

Record-surface defects: F-1 (clause falsifies the union
measure), F-2 (ROWS mis-seat), F-3 (unmeasured verdict claimed
as probed), F-4 (byte figure misstated). Evidence notes: F-5,
F-6. All defect_* pins assert the FIXED state and are
expected-red until a corr lane lands.

## Corrective addendum (corr-w25-memfd-secret)

Corr lane `corr/w25-memfd-secret` branched off
`origin/wave1-integration` tip `6ea32d958`. F-W25MS-REV-1
and F-W25MS-REV-2 were already closed integrator-side at
base (verified green, not re-done). The remaining findings:

| id | status | closure |
|----|--------|---------|
| F-W25MS-REV-3 | CLOSED | `mmap(secretmem_fd, MAP_PRIVATE) = -1 EINVAL` now measured on 6.8.0-1061-aws: probe source + .out + .strace at `kernel/logs/corr-w25-memfd-secret/mmap-private-probe.*`; the `host-probe.log` corr addendum records the verdict + verbatim strace line. The four claim surfaces stay -- now backed. |
| F-W25MS-REV-4 | CLOSED | The misstated figure healed to the measured +32B `.rodata` section delta (`0x10fe0 -> 0x11000`, ~19B identifiable literals) on the lane doc, impl pin header, impl sidecar, and TRACK-U impl row. |
| F-W25MS-REV-5 | CLOSED | `kernel/logs/w25-memfd-secret/dry-run.strace` re-captured unfiltered (`strace -f`, no `-e` filter) under the documented persona envelope on the same kernel; the four `fstat(3, ...)` calls the old envelope dropped are in the trace (7 `memfd_secret(`, `killed by SIGBUS`, 37 `write(300,)` marks). Receipt: `kernel/logs/corr-w25-memfd-secret/strace-regen.txt`. |
| F-W25MS-REV-6 | CLOSED | Real `sudo -n unshare --fork --pid --mount-proc` envelope recorded on every lane-owned surface (bare `-Urn` leaves the persona on host pids -- the shorthand was a record defect); carrier vintage narrated honestly (the committed carrier log predates the fv union -- it is the lane-tip carrier wire, not a merged-tree re-run); `.gitignore` gained `!kernel/logs/w25-memfd-secret/**/*.strace` + the corr-dir `.log/.txt/.strace/.out/.c` negations. |

Defect pins: `defect_F_w25ms_rev3` flips on the committed
MAP_PRIVATE measurement (the `probe.contains("MAP_PRIVATE")`
arm via the host-probe.log addendum); `defect_F_w25ms_rev4`
flips on the corrected byte figures; rev1 + rev2 were already
green at base. See `docs/tracku/CORR_W25_MEMFD_SECRET.md`.
