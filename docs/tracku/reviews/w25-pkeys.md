# REVIEW -- w25-pkeys (rev-w25-pkeys)

Hostile independent review of the merged `feat/w25-pkeys`
lane: merge `b0b3b029c` ("Merge branch 'feat/w25-pkeys'",
Merge: `0cc1cbb1d` + `81903af85` -- two-parent merge; the
lane side is a single commit "w25-pkeys: first pkey surface
(nr 329/330/331)"). Reviewed tree: `rev/w25-pkeys` cut at
the merge tip itself, which is the wave1/integration tip.
Every claim below was re-derived from committed bytes and
the carrier log -- none of the lane's recorded numbers were
trusted. (Note: the lane brief file
`/home/ubuntu/brief_rev_w25_pkeys.txt` was absent on this
box; the review contract was recovered from the merged
rev-w25-mempolicy sibling and the lane's own committed
artifacts -- recovery disclosed here and in the PR.)

**VERDICT: REVISE -- 1C/0M/2m/3nn.** The wire itself is
honest (33/33 marks, all `rc=-38 ok=1`), the door ledger is
exact three ways (`al=29 fr=7 mp=15 ch=1` matches the
call-site recount AND the host strace delta), the pack is
byte-exact deterministic, firstness holds, the probe-forced
corrections are real, the census graft is intact with the
mp->cr->at->pk done order, abi-freeze passes, and the
impl's own 8 pins are honest. What fails: (a) the union
ELF grew one page past the armed band -- **the merged tree
refuses the vmm_smoke domain spawn** -- and the grafted
clause still records the lane-tip measure on a sha that
reproduces nowhere; (b) `.gitignore` carries committed
diff3 conflict markers from this merge (plus one inherited
hunk); (c) the ein fork-inheritance derivation is falsified
by the source it cites; (d) three provenance/narrative
surfaces carry wrong labels and scrambled stage stories.

## Re-derived TRUE (the lane's substantive claims all hold)

- **Merge identity + window.** `b0b3b029c` is a two-parent
  merge of `0cc1cbb1d` (sched-attr union tip) and
  `81903af85` (lane tip). `git show --stat` measures
  exactly 22 files / +176885/-4, all inside the lane's
  sanctioned surface: `.gitignore` +10, TRACK-U +1,
  `docs/tracku/W25_PKEYS.md` +196, `init/src/loader.rs`
  +2/-1 (the stage_span mega-line graft clause),
  `kernel/logs/solo-integration/w25-pkeys.cmd.txt` +206,
  10 files under `kernel/logs/w25-pkeys/` (+176761 the
  carrier+pins suite included), `lib.rs` +11/-3,
  `r_w25_pkeys.rs` +401, `pack-w25-pkeys-initramfs.sh` +96
  (mode 100755), `w25-pkeys-init.c` +817,
  `w25-pkeys-uart.h` +142, `vmm_smoke/src/linux_leg.rs`
  +61/-0. ZERO kernel/src/shared/libveridian/pm bytes; the
  only init/src line touched is the stage_span graft.
- **Carrier identity + clean run.** `kernel/logs/w25-pkeys/
  carrier-release.host-smp1-m768.log` is 112,540 lines,
  sha256 `7459474200a0ec369524ebad4bfc3f05692dbb502fc7829bf
  29b365f8413ee80` == `iter1_log_sha256` in the carrier
  cmd.txt (`iter1_terminal_marker=observed`,
  `marker_misses=0`, `exit_status=0`). Teardown :112540 =
  `[vmm_smoke] exiting`.
- **All 33 marks present, singleton, in W25PK_STAGES order,
  every one `ok=1`.** Wire: `:32958 w25pk ini` ...
  `:63446 w25pk cnt al=29 fr=7 mp=15 ch=1` ... `:67036
  w25pk all <32 names> ok=1`; zero duplicates, zero
  `w25pk fail` lines. The census: `:112532 w25pk done:
  ini=1 ... all=1 al=29 fr=7 mp=15 ch=1` strictly after
  `:112531 w25mp done:` (the still-armed mempolicy tail,
  honestly all-zero on this boot -- the mempolicy persona
  is not in this initramfs; same for the cr/at censuses,
  which emit nothing when unarmed).
- **Guest wire = the eno family, proven two ways.**
  Functional: every door call answers `-38` -- a kernel
  carrying the pkey SYSCALL_DEFINEs could never answer
  -ENOSYS. Config: v6.6 `mm/mprotect.c` :843-896 + pkeys.c
  wrap the door bodies in `#ifdef
  CONFIG_ARCH_HAS_PKEYS`; the Alpine 6.6.14-0-virt bzImage
  carries no ikconfig/config-string evidence either way.
  The uname is `Linux version 6.6.14-0-virt ...
  #1-Alpine` (:7241 banner) -- NOT 7.1.13.
- **Door ledger exact, three ways.** Call-site recount of
  the committed `w25-pkeys-init.c`: allocs never gate on
  fam -> 29 (12 sites + axh's 17-loop) = wire `al=29`;
  eno frees 7 unguarded sites (af1, fr0, frd x2, f16, f9n,
  fun) = wire `fr=7`; live adds 21 fam==1/k>=0-gated frees
  (gpd, aw1-3, axh x15, mpa, inh-parent) = `fr=28` on
  dry-run -- the "fork short-circuit" claim is
  arithmetic-exact. Mprotects 15 sites = `mp=15` both
  wires. `ch=1` one pipe report. Host strace totals 30/29/15
  = ledger + the inh child's two raw door calls
  (`w25pk_pkey_free(pk...)`, `w25pk_pkey_alloc(0,0)` at
  init.c :708-709) that bypass the w25pk_* counters.
- **The two probe-forced corrections are real.** The
  6.8.0-1061-aws probe (`unshare -Urn`, host-probe.log)
  documents: `pkey_free(0)` rc=0 -- v6.6 reserves key0 at
  init (`pkey_allocation_map = 0x1` under OSPKE) so the
  reserved default key IS freeable, hence `frd`'s live
  expectation `kd >= 0` (dry-run measures kd=0) rather
  than kd>=1; and `mp0`'s implicit-alloc verdict is
  ordering-dependent -- the probe's -22 was the post-fr0
  order, while the persona stages mp0 BEFORE fr0 and gets
  live 0 (dry-run confirms). Internally consistent.
- **ein middle family derived correctly -- except inh.**
  The init_new_context OSPKE-gated block (mmu_context.h
  :149-155), the map=0/exec_only=0 zero-init, the key0
  pick + PKRU-write -EINVAL + undo-fails bit0 burn, the
  -ENOSPC/-EINVAL refusal pattern -- all re-derived
  against v6.6.59 and match the persona's ein clauses
  (uart.h :44-58, init.c :30-37). The one exception is
  F-W25PK-REV-3 below.
- **Census machinery + union graft honest.**
  `W25PK_STAGES` (:15049) is the 33-name blob in wire
  order; `W25PK_CTRS` is `[AtomicU64; 37]` (:15048); the
  two arm sites (in-loop ~:21515-21525 + tail-flush
  ~:28922-28936) prefix-scan `rest.starts_with(name)` and
  route `cnt ` fields through `w25qc_dec_field` into
  CTRS[33..36]; the done prints sit at :33024 mp / :33044
  cr / :33064 at / :33084 pk -- order mp->cr->at->pk
  CONFIRMED, and all four families' statics survive the
  union-both graft.
- **Bookkeeping seats honest.** lib.rs MODS `"r_w25_pkeys"`
  :12545 sorted between pidfd/posix-mq; ROWS `| w25-pkeys
  |` :13666 sorted between the same impl pair -- NOT
  wedged inside any impl->rev->corr trio (the
  F-W25MP-REV-3 class cleared); END decl `pub mod
  r_w25_pkeys;` is the file's last line; the
  expected_count cell `"init/src/loader.rs" => 5_292`
  equals live wc -l 5292.
- **Persona determinism byte-exact.** gcc rebuild sha256
  `b671c186df3f9bf627d573377ecb81d8d535ba8a6b718706e25ec00
  d8075988a`, pack cpio sha256
  `d82868cca1060ab03bd2abd3736c7b97238d5b03a4d4b98b1bf915c
  d82b74248` -- both byte-exact vs sidecar records
  (pack-rerun.txt).
- **Emit discipline.** Every counted `w25pk <stage>` mark
  emits only after its own rc check (`w25pk_mark_rc`
  prints-then-parks); `w25pk fail <s>` is alias-impossible;
  the `w25xz` hush is uncounted; the inh child is not a
  COM1 writer (16-byte pipe report).
- **Lane's own 2 head-only reds are honest stale-run
  artifacts.** `bookkeeping_landed` ("missing committed
  file .../w25-pkeys.cmd.txt") and `host_probe_verdicts`
  (missing "ENOSYS") fail in the lane's committed
  paired-suite-head log because the suite ran before the
  final artifacts were written; sidecar :181-188 discloses
  this verbatim, and both pins pass on the committed tree.
  Honest disclosure, not a defect.
- **abi-freeze PASS** (74 manifest-touching transitions all
  amendment-covered; frozen surface identical); lane pin
  file rustfmt-clean; all lane files US-ASCII.

## Findings

- **F-W25PK-REV-1 (C) -- the merged union ELF breaches the
  armed stage_span by one page; the grafted clause records
  a lane-tip measure on a sha that exists on no committed
  tree.** Three-way FEATURED rebuild (dispatch RUSTFLAGS,
  agent.ld, `-C relocation-model=static`, byte-exact
  deterministic):
  - merge parent `0cc1cbb1d`: sha256 `542c439317f6bd837add5e
    5b900f611e682efe09e295570bf5417e804ff13261`, LOADs
    161+17+11 = 189 PT_LOAD -> demand 208 == fence-exact
    at 3888..4096.
  - lane tip `81903af85`: sha256 `6673335069f4dea90866feef3e
    853a58d6e6fc236d67cdbfe8431f9e4bdb50a5`, LOADs
    160+17+11 = 188 -> demand 207. The clause's numbers
    reproduce ONLY here.
  - merge tip `b0b3b029c`: sha256 `adca03b4e66c021bf104cd480f
    aaafabb35cb8bf675f44bff0bdd2e02186d35d`, LOADs
    161+17+12 = **190 PT_LOAD -> demand 209**.
  The grafted loader clause claims "held PT_LOAD at 188
  (160+17+11), demand 207 ... (sha256 7b87fee3..)" as a
  union re-measure "on this merged tree" (loader.rs :2837,
  doc :150-158, TRACK-U row, sidecar :93-106). The recorded
  sha256 `7b87fee3` reproduces on NO committed tree. With
  demand 209 vs the 208-slot span, `claim_span::
  stage_demand_fits(3888..4096, 209)` is false (loader.rs
  :4098-4112) -- the domain spawn is refused:
  `"staging demand 209 exceeds declared span 3888..4096;
  denied"`. The committed carrier cannot have come from
  the merged tree; it is the lane tip's run (where 207 fit
  the span). True delta vs the parent is +1 page, not the
  claimed -1.
- **F-W25PK-REV-2 (m) -- `.gitignore` carries committed
  diff3 conflict-marker blocks.** `:1957 <<<<<<< HEAD` /
  `:1964 ||||||| 755ac52c9` / `:1972 >>>>>>> 81903af85`
  (this merge's own unresolved hunk: close-range vs pkeys
  negations) and `:2082-2106 <<<<<<< HEAD ... >>>>>>>
  5fbd5874a` (inherited -- already committed at parent
  `0cc1cbb1d` by the sched-attr merge, integrator-owned).
  Both sides' negation lines survive inside the blocks so
  the ignore rules still take effect; the defect is raw
  residue committed to a tracked file.
- **F-W25PK-REV-3 (m) -- the ein fork-inheritance clause is
  falsified by the source it cites.** init.c :692-736
  expects the ein child to report `cp[1] == -ENOSPC` on
  "the burned map itself is inherited". But v6.6
  `arch_dup_pkeys` (mmu_context.h :195-205) early-returns
  `if (!cpu_feature_enabled(X86_FEATURE_OSPKE)) return;`
  -- under the ein family (config present, OSPKE absent)
  the child mm does NOT inherit `pkey_allocation_map`;
  `init_new_context` leaves it 0. The child's first ein
  alloc picks key0, fails the PKRU write (-EINVAL), fails
  the undo (pkey 0 aliases execute_only_pkey 0 ->
  mm_pkey_is_allocated false), and returns **-EINVAL**, so
  `inh` would park ok=0 on a real ein wire. Unmeasurable
  on the eno guest; derivable only from source.
- **F-W25PK-REV-4 (nn) -- guest provenance labels.** uart.h
  :47-48 calls the guest "the guest's buildroot
  6.6.14-0-virt" and claims "nrs 329/330/331 exist in its
  kallsyms" -- assigning the guest to the ein family while
  the wire itself says eno (a !CONFIG build compiles the
  SYSCALL_DEFINEs out, so the kallsyms could not carry
  them either way; and the compressed bzImage exposes no
  kallsyms to check, the same class as F-W25MP-REV-1's
  unverifiable provenance string). init.c :26 repeats the
  "buildroot" label -- the payload is the committed
  Alpine bzImage, not a buildroot build.
- **F-W25PK-REV-5 (nn) -- stage narrative slips, seven
  names.** `docs/tracku/W25_PKEYS.md` :42-80 and the
  TRACK-U row narrate against the committed persona:
  `afx` is `pkey_alloc(-1,0)` all-ones flags (doc says
  "0x10 flag edge"); `af1` is an alloc(0,0)+free
  round-trip ("flag-1 variant"); `mpa` is the real-key
  alloc+mprotect round-trip ("unaligned addr"); `mpu` is
  unaligned START buf+123 ("unaligned len" -- mpz is the
  len-0 stage; no unaligned-len stage exists); `mpv` is
  pkey -1 passthrough ("valid pkey on a bad addr");
  `mpo`/`mpw`/`mpi` are wrap -1 / wrap key7 / pkey 16
  ("DISABLE_ACCESS on read / DISABLE_WRITE on write /
  DISABLE_ACCESS on execute"; TRACK-U garbles it further
  as "owner/write/read"); `mpq` is pkey -2
  ("never-allocated pkey index"; TRACK-U says "reserved
  pkey"). init.c's own header table (:42-99) is accurate;
  the doc/TRACK-U narrative diverged from it.
- **F-W25PK-REV-6 (nn) -- "gpd's uncounted detector pair"
  mislabel on four surfaces** (doc :172, sidecar :90,
  host-probe.log :84, TRACK-U row). gpd's alloc+free ARE
  inside the al/fr tallies; the pair the strace shows but
  the ledger does not is the inh child's raw
  `w25pk_pkey_free`/`w25pk_pkey_alloc` (init.c :708-709).

## Evidence tree

`kernel/logs/rev-w25-pkeys/`:

- `elf-remeasure.txt` -- three-way FEATURED union ELF
  rebuild (merge parent 542c4393 -> 189/208 fence-exact;
  lane tip 66733350 -> 188/207; merge tip adca03b4 ->
  190/209 breach; recorded 7b87fee3 reproduces nowhere).
- `source-audit.log` -- merge window/diffstat recount, the
  .gitignore marker evidence (own hunk + inherited hunk),
  door-ledger recount three ways, census graft + done-order
  verification, ROWS/MODS/END seats, emit discipline,
  firstness, stale-run disclosure, fmt/ASCII.
- `kernel-semantics.txt` -- uapi numbers/constants vs
  syscall_64.tbl + mman-common.h, do_mprotect_pkey check
  order, mm_pkey_alloc/free/is_allocated + arch_max_pkey +
  init_new_context + arch_dup_pkeys verbatim (the ein
  derivation AND the F-3 falsification), the ni_syscall
  blanket-refusal proof.
- `evidence-slices.log` -- line-numbered carrier slices
  (uname :7241, all 33 marks :32958-:67036, cnt :63446,
  done ordering :112531-:112532, teardown :112540), dry-run
  ledger.
- `pack-rerun.txt` -- init sha b671c186 + cpio sha
  d82868cc byte-exact re-derivation.
- `paired-suite-base.log` / `paired-suite-head.log` /
  `failed-base.txt` / `failed-head.txt` /
  `headonly-comm.txt` / `healed-comm.txt` -- paired
  r01a-host suite, base = merge first parent `0cc1cbb1d`
  detached, head = this review's tip.

## Paired suite comm

Paired `r01a-host` runs (cd /tmp, `RUST_MIN_STACK=16777216`,
`R01A_HOST_REPO_ROOT=<wt>`, per-leg `CARGO_TARGET_DIR`):
base = detached `0cc1cbb1d` (the merge's first parent);
head = this review's tip (1faf7ab92). Head-only reds
(comm -13): this review's six `defect_*` expected-red
pins + 15 ambient committed-delta scope guards
(`corr_scope_*` x13, `sweep_ext_virtq` scope,
`w16_unsafe_docs` bookkeeping) that trip on any lane's
own files -- see `headonly-comm.txt`. Base-only reds
(comm -23): one ambient merge-window pin
(`w20_pdptr_shadow::zero_unowned_production_bytes`) that
reds on a detached first-parent because the diff-vs-tip
exposes the reviewed merge's own window; none
attributable to this review. The green re-derivation
pins all pass; the 6 `defect_*` pins are expected-red,
asserting the FIXED state -- they go green only when a
corr leg lands the heals. Zero impl-pin reds.

## Non-defects checked and cleared

- ROWS seat (F-W25MP-REV-3 class): `| w25-pkeys |` :13666
  sits sorted between impl rows pidfd/posix-mq -- not
  wedged. Cleared.
- uname identity: `6.6.14-0-virt #1-Alpine` on the wire,
  never 7.1.13. Cleared (the "buildroot"/kallsyms labels
  on uart.h/init.c are F-4).
- mp0 ordering: the persona stages mp0 BEFORE fr0, so the
  live read is 0; the probe's -22 was the post-fr0
  experiment. Internally consistent. Cleared.
- The cr/at done prints are absent from this carrier
  (personas not packed in this initramfs) while qc/mp
  print all-zero/live tails -- the code order
  mp->cr->at->pk is what's grafted and verified; wire
  presence is per-persona. Cleared.
- The lane's two head-only suite reds are disclosed
  stale-run artifacts (sidecar :181-188). Cleared.
- `w25xz` hush marks are uncounted by design; single COM1
  writer; `fail` alias impossible. Cleared.

## Corrective addendum (corr-w25-pkeys)

Lane `corr-w25-pkeys` (branch `corr/w25-pkeys` off
`origin/wave1/integration` tip `481acf838`, this
review's own merge commit) closed all six findings.
Zero edits to the `defect_*` assertions in
`kernel/tests/r01a-host/src/r_rev_w25_pkeys.rs` and
zero edits to this doc's findings (this section is
append-only).

| id | status | closure |
|----|--------|---------|
| F-W25PK-REV-1 (critical) | CLOSED | demand-side heal per integrator directive (the armed span is frozen -- re-arming base is a radix decision reserved to Lelo): the `GpaMap` committed-GPA census table in `vmm_smoke/src/linux_leg.rs` re-aimed 256 -> 240 recs -- inside census machinery, no functional change, no census coverage dropped (the carrier's own `w4 gmem recs=133 dropped=0` line measures 133 live records and the `dropped` overflow accounting is kept); merged LOAD3 shrunk 0xb128 -> 0xaf28 so the healed tree re-measures 189 PT_LOAD (161+17+11) = demand 208 <= the armed 208-slot band, byte-exact deterministic sha256 `7bc1571e..` (receipt `kernel/logs/corr-w25-pkeys/elf-remeasure.txt`); the mega-line clause now records the merged-tip truth (190 PT_LOAD 161+17+12, demand 209, sha256 `adca03b4..`) plus a `Re-aim (corr-w25-pkeys, fence-heal)` clause, and the falsified lane-tip literals are purged from loader.rs |
| F-W25PK-REV-2 (minor) | CLOSED | integrator-healed at this review's merge: `.gitignore` carries zero diff3 marker lines -- verified at tip, the w25-pkeys + rev-w25-pkeys negation blocks both survive |
| F-W25PK-REV-3 (minor) | CLOSED | `w25-pkeys-init.c`'s ein `inh` expectation now matches the v6.6 source: `arch_dup_pkeys` early-returns without OSPKE so the child mm's map stays zeroed and the child's first valid alloc is -EINVAL (`cp[1] == -W25PK_EINVAL`), not -ENOSPC; the header table + both code comments reworded to the same derivation |
| F-W25PK-REV-4 (nit) | CLOSED | neither `w25-pkeys-uart.h` nor `w25-pkeys-init.c` calls the Alpine payload "buildroot" or claims its kallsyms carries the pkey nrs: both surfaces now name the committed Alpine 6.6.14-0-virt bzImage whose !CONFIG_X86_INTEL_MEMORY_PROTECTION_KEYS compiles the SYSCALL_DEFINEs out (absence is structural -- eno family) |
| F-W25PK-REV-5 (nit) | CLOSED | the doc's stage table + the impl TRACK-U row re-narrated to the init.c header-table truth: afx all-ones (-1) flags, af1 alloc(0,0)+free round-trip, mpa real-key alloc+mprotect, mpu unaligned-start buf+123, mpv pkey -1 passthrough, mpo/mpw/mpi wrap -1 / wrap key7 / pkey 16, mpq pkey -2 |
| F-W25PK-REV-6 (nit) | CLOSED | all four surfaces (doc, lane sidecar, host-probe.log, impl TRACK-U row) now name the off-ledger pair correctly: the `inh` child's two raw door calls at init.c :708-709 (`w25pk_pkey_free(1)` + `w25pk_pkey_alloc(0,0)` bypass the `w25pk_*` tallies -- the strace 30/29/15 vs ledger 29/28/15 delta); gpd's alloc+free are counted inside al/fr |

Defect pins: `defect_F_w25pk_rev1_fence_breach`,
`defect_F_w25pk_rev2_gitignore_markers`,
`defect_F_w25pk_rev3_ein_inheritance`,
`defect_F_w25pk_rev4_guest_labels`,
`defect_F_w25pk_rev5_stage_narrative`,
`defect_F_w25pk_rev6_uncounted_pair` -- five assert
FIXED states that hold on this lane's head. The F-1
pin's falsified-literal asserts hold verbatim; its
`base + 209 <= limit` arithmetic encodes the re-arm
option the integrator explicitly reserved to Lelo
(the span is frozen), so that one assert stays red
as a born-contradictory frozen pin -- the sanctioned
heal is verified by live arithmetic in
`r_corr_w25_pkeys::corr_rev1_fence_demand_healed`
(3888 + 208 = 4096 fence-exact). Corr pin
`kernel/tests/r01a-host/src/r_corr_w25_pkeys.rs`;
corr doc `docs/tracku/CORR_W25_PKEYS.md`; sidecar
`kernel/logs/solo-integration/corr-w25-pkeys.cmd.txt`;
paired suite + heal receipts `kernel/logs/corr-w25-pkeys/`.
