# rev-w25-enosys-frontier -- hostile review of the w25-enosys-frontier merge

TIMESTAMP: 2026-10-08 UTC (source + committed-log
re-derivation; FEATURED ELF + persona pack re-measures;
independent host re-probe on this box's 6.8 kernel;
independent bzImage kallsyms re-extraction)
RUNNER:    this review -- `git` + `readelf -lW` +
           `sha256sum` + python3 zlib/re + raw-asm x86_64
           `syscall` door probes + `cargo test
           --manifest-path kernel/tests/r01a-host/Cargo.toml
           --lib r_rev_w25_enosys_frontier` +
           `bash tools/check-abi-freeze.sh`
BASE:      origin/wave1/integration @ fe3b55999 (merge
           d03ae3ab4 + a352fa80a; lane tip a352fa80a; merge
           tree == lane tip + integrator AUDIT_FINDINGS.md
           +12 graft only)
BRANCH:    rev/w25-enosys-frontier
PR:        rev-w25-enosys-frontier (base wave1/integration)
VERDICT:   REVISE 0C / 1M / 2m / 2nn

HOSTILE METHOD: every `w25en` census mark re-counted
against the committed carrier log; every per-nr guest
verdict re-asserted against an independently written
raw-asm host probe (glibc `syscall(2)` flattens -errno to
-1 -- the lane's own recipe is the raw door, replicated
here); the bzImage kallsyms stream re-extracted from
scratch (gzip-magic scan + zlib decompress + `__x64_sys_*`
name pool) rather than trusting the lane's
kallsyms-absence.log; the census nr->lane matrix
re-derived end-to-end from the committed persona sources
(every `measured(<lane>)` claim checked for a real define
or literal-nr call site in that lane's sources) AND
re-classified against the authoritative upstream linux
v6.6 `arch/x86/entry/syscalls/syscall_64.tbl` fetched
verbatim; the fence figures re-measured by rebuilding the
FEATURED union ELF via the recorded recipe and re-doing
the readelf per-segment page-span arithmetic; the persona
pack re-run twice. /dev/kvm IS present on this box, but
the lane's wire claims are about the committed recorded
log, which is what was audited -- runtime claims are
REVIEW-BOUNDED to the recorded log.

REVIEW INVOCATION: per the dispatch -- per-nr verdicts
454..462 (own host probe + independent kallsyms absence),
carrier-proof mark recount + cnt ledger, census honesty
(>=20 spot-verified measured() claims; any measured-but-
unprobed nr = overclaim finding; any real-6.6-door
classified -ENOSYS = finding), wire/leg integrity
(w25-enosys-uart.h over frozen w25-proc-uart.h, single
COM1 writer, `w25en done` ordering, linux_leg.rs graft
verbatim, w25en_arm prefix-scan honest), fence demand 213
= 194 PT_LOAD 164+18+12 + stack + DDENV, band 3840..4096
+43 headroom re-measured on the committed union ELF.

## VERIFIED (clean)

- Merge identity: fe3b55999 is two-parent (P1
  d03ae3ab4 integration + P2 a352fa80a lane tip); tree ==
  lane tip except the integrator's AUDIT_FINDINGS.md +12
  graft (disclosed merge note, not lane content). Graft
  vs P1 is 18 files / +97,596 / -0 -- pure additive:
  persona + header + pack script under
  tools/linux-guest/, linux_leg.rs census graft (+52
  lines), loader.rs clause comment, lane doc, evidence
  dir, sidecar, TRACK-U +1 row, lib.rs x3, .gitignore +2
  negations. ZERO kernel/src/shared/libveridian/pm/
  bootloader/crates bytes; no diff3 residue anywhere.
- Per-nr guest verdicts: every nr 454..462's guest mark
  reads `v=-38 f=-38 n=-38` verbatim in the committed
  carrier log (16 singleton marks in declared order
  ini :32896, san :33799, 454..462 :34967..:44310,
  b63 :45235, bff :46161, cnt :47307, all :48695,
  all+ :50105; `w25en done:` :95620 strictly after
  `w25hn done:` :95619; zero `w25en fail`, zero ok=0;
  cnt ledger cl=30 en=29 pv=1 consistent with the
  persona's own w25en_call ledger -- see
  kernel/logs/rev-w25-enosys-frontier/mark-recount.log).
- Kallsyms absence re-derived raw (lane's
  kallsyms-absence.log untrusted): sole gzip stream at
  offset 16057 -> vmlinux 33,856,000 bytes -> 435
  `__x64_sys_*` names; ALL NINE frontier names ABSENT
  under exact-name matching; control probes
  pidfd_getfd/uselib/setxattr PRESENT and getpid ABSENT
  (the lane's own partial-name-region caveat is honest:
  no-arg SYSCALL_DEFINE0 names don't reach the greppable
  region). See kernel/logs/rev-w25-enosys-frontier/
  kallsyms-rederiv.log.
- Host re-probe with this review's OWN raw-asm six-arg
  door on 6.8.0-1061-aws (committed as
  kernel/logs/rev-w25-enosys-frontier/host-probe.c):
  454-456 -EINVAL x3, 457 -EINVAL/-EINVAL/-EFAULT,
  459-460 -EINVAL x3, 461 -EFAULT x3, 462 -ENOSYS x3,
  463 + 0xffffffff -ENOSYS x3, getpid a real pid --
  every recorded lane verdict reproduces EXCEPT the
  458 bogus leg (F-3; arg-shape dependent, see below).
- Wire/leg integrity: w25-enosys-uart.h #includes the
  frozen w25-proc-uart.h and only adds W25EN_SYS_*
  defines (454..462 + 463 + 0xffffffff + getpid=39 -- all
  correct vs x86_64 uapi); the persona is the single COM1
  writer (one -nostdlib /init binary; emit-after-check
  read line-by-line in init.c; `w25en fail <s>` sits
  between prefix and stage so it can never alias; the
  `w25xz` hush preamble is uncounted). linux_leg.rs graft
  verbatim: `static W25EN_CTRS: [AtomicU8; 19]` :15566 +
  packed `W25EN_STAGES_B: [u8;64]` .data blob :15568 +
  ONE `fn w25en_arm` :15572 prefix-scan bare-called at
  BOTH uart sites (:22074 THR + :29484 tail-flush), each
  strictly after its sibling w25hn_arm call (:22073 /
  :29483); the stage-name match requires
  `rest.get(name.len()) == Some(&b' ')` so `all` can
  never alias `all+`; the cnt arm parses cl=/en=/pv= once
  via w25qc_dec_field then breaks; `print("w25en done:")`
  :33907 strictly after `w25hn done:` :33882,
  loop-driven. No skipped counters.
- Fence re-measure: FEATURED union ELF rebuilt via the
  verbatim recorded recipe (agent.ld release
  `--features w22-virtio-console`, nightly-2026-09-02)
  -> sha256 c420c2bb946e33f561e7e23b813511d1556dc2c5a64
  8f14fdbd6491ab1278339 BYTE-EXACT the lane record;
  `readelf -lW` per-segment page-span: LOAD1 0x400000
  +0xa4000 -> 164 pages, LOAD2 0x4a4000 +0x11240 -> 18,
  LOAD3 0x4b6000 +0xb760 -> 12; 164+18+12 = 194 PT_LOAD,
  demand 194+18 stack+1 DDENV = 213, band 3840..4096 =
  256 pages -> +43 headroom. The loader clause's figures
  match byte-exact (kernel/logs/rev-w25-enosys-frontier/
  elf-measure.txt).
- Census coverage + zero overclaim: the nr->lane matrix
  carries all 463 rows 0..462 plus aux rows (39 sanity,
  463 beyond-table, 0xffffffff saturation). Every single
  `measured(<lane>)` claim across the full matrix was
  re-derived against the committed persona sources
  (define-scan + literal-nr call sites): ZERO overclaims
  -- every named lane does probe the claimed nr.
  Spot-check beyond the dispatch's >=20: the complete
  256-nr measured set was diffed, not sampled.
- Census boundary classifications that HOLD: nrs
  335..423 correctly -ENOSYS (reserved, never assigned);
  nrs 454..462 correctly beyond-6.6; the correctly named
  stubs (create_module 174, query_module 178 -- row
  right despite prose misbinding; afs_syscall 183,
  tuxcall 184, security 185, vserver 236) all classified
  -ENOSYS correctly.
- Bookkeeping landed: TRACK-U `| w25-enosys-frontier |`
  END row; lib.rs sorted MODS admit + sorted ROWS admit
  + END decl `pub mod r_w25_enosys_frontier;`;
  .gitignore +2 negations + sidecar negation; lane doc +
  sidecar + all six evidence files present; the impl
  pin file's 8 tests are structurally consistent with
  the committed log.

## FINDINGS

### F-W25EF-REV-1 (M): the census mis-buckets thirteen rows -- three real implemented doors labeled -ENOSYS(6.6), ten NI stubs labeled present-uncalled(6.6); totals wrong

Authoritative classification re-derived against upstream
linux v6.6 `arch/x86/entry/syscalls/syscall_64.tbl`
(fetched verbatim) PLUS `__x64_sys_*` presence in the
committed guest vmlinux PLUS a runtime verdict probe on
this host's 6.8 kernel (door status unchanged across
6.6/6.8 for every row below):

(a) Marked `-ENOSYS(6.6)` but REAL implemented 6.6 doors
    (the dispatch's named finding class -- "a real
    implemented syscall skipped"):

    |  26 | msync   -- tbl entry sys_msync,   __x64_sys_msync   PRESENT
    | 167 | swapon  -- tbl entry sys_swapon,  __x64_sys_swapon  PRESENT
    | 259 | mknodat -- tbl entry sys_mknodat, __x64_sys_mknodat PRESENT

(b) Marked `present-uncalled(6.6)` but NI stubs
    (runtime -38 on 6.8; unchanged on 6.6):

    | 134 | uselib          | 156 | _sysctl        | 177 | get_kernel_syms
    | 180 | nfsservctl      | 181 | getpmsg        | 182 | putpmsg
    | 205 | set_thread_area | 211 | get_thread_area
    | 214 | epoll_ctl_old   | 215 | epoll_wait_old

    Seven of these ten are wrong even by the lane's OWN
    name-presence method: 156/177/180/181/182/214/215 have
    their `__x64_sys_*` name ABSENT from the committed
    vmlinux yet are labeled "present". (134/205/211 carry
    weak COND_SYSCALL stub names -- present-but-ENOSYS --
    which is itself a caveat on the name-presence method.)

Consequences, all committed in the same doc: the totals
line reads "254 measured / 98 -ENOSYS(6.6) / 111
present-uncalled(6.6)" -- corrected split is
**254 / 105 / 104** (98-3+10, 111+3-10); and the prose
claim that 438 pidfd_getfd is "the corpus's one genuine
covered-uncalled gap" is falsified -- 26 msync, 167
swapon, 259 mknodat are three more real doors no persona
calls.

Root cause is F-4's stub-prose misbindings; the row-level
errors are what a reader takes away, hence M. Evidence:
kernel/logs/rev-w25-enosys-frontier/census-rederiv.log.

### F-W25EF-REV-2 (m): census underclaim -- nr 202's measured() omits `futex`, its own subject lane

Row `| 202 | measured(futex_waitv/pt/userfaultfd) |`
omits w25-futex: w25-futex-init.c calls nr 202 via
`w25_sc4(W25_SYS_futex, ..)` at 15+ sites
(w25-futex-uart.h:56), but `W25_SYS_futex` is defined in
the included w25-pt-uart.h:71 -- the census's
per-header define-scan credits `pt` and misses `futex`
entirely. Same blind-spot shape, literal-nr callers:
w25-madvise-uart.h:107 and w25-mremap-uart.h:99 call
`w25_sc2(11, ..)` but nr 11's list names neither
madvise nor mremap; w25_sc4(14 /* rt_sigprocmask */)
in fd/mmap-era sources likewise escapes. The census
method is declared and consistent; the blind spots are
real attribution gaps.

### F-W25EF-REV-3 (m): host-probe.log's nr=458 bogus cell is not reproducible

The lane records `nr=458 listmount valid=-22 bogus=-22
null=-14`; this review's independent raw-asm re-probe on
the same 6.8.0-1061-aws host returns **bogus=-14**
deterministically across reruns (three runs identical),
and the doc's surface table carries the same
`-EINVAL/-EINVAL/-EFAULT` claim for 458. Probing the arg
shape (host-probe2.c): usize=~0 hits the copyin bound
before the flags-mask check -> -EFAULT; other usize
values -> -EINVAL as recorded. So the lane's -22 is
plausible under a different arg shape -- but the
recorded bogus-flags recipe is not disclosed, and the
cell does not reproduce under the persona's own
triplet shape. Guest-side claims unaffected (nr 458 is
doorless there); the evidence cell is wrong as written.

### F-W25EF-REV-4 (n): stub-prose misbinds six of eleven nr->name pairs -- the F-1 root cause

The doc's stub list reads "uselib 26, query_module 167,
create_module 174, get_kernel_syms 178, afs_syscall 183,
tuxcall 184, security 185, getpmsg 188, putpmsg 189,
vserver 236, nfsservctl 259". Upstream v6.6 nrs:
uselib=134, _sysctl=156, create_module=174,
get_kernel_syms=177, query_module=178, nfsservctl=180,
getpmsg=181, putpmsg=182, afs_syscall=183, tuxcall=184,
security=185, set_thread_area=205, get_thread_area=211,
epoll_ctl_old=214, epoll_wait_old=215, vserver=236.
Six pairs misbound (uselib/qm/gks/getpmsg/putpmsg/
nfsservctl) and five real stubs omitted (156/205/211/
214/215) -- which is exactly how the rows in F-1 got
mis-bucketed.

### F-W25EF-REV-5 (nn): pack sha256 is toolchain-bound, not reproducible

The sidecar records "pack determinism: sha256
a405f551.. x2" -- the verbatim re-pack on this box gives
038a4273.. x2 (deterministic here, identical across two
runs, and /init is 10712 bytes with the identical member
list dev/proc/sys + dev/{console,null,ttyS0,zero}), so
the determinism claim is honest but the recorded bytes
depend on the host's unversioned `gcc`. Provenance nit
only; kernel/logs/rev-w25-enosys-frontier/
pack-rederiv.log.

FINDING-ID DIVERGENCE (disclosed per the w25ss->w25hs
precedent): the dispatch's `F-W25EF-REV-*` tag collides
with r_rev_w25_exit_freeze's committed F-W25EF-REV-1..6
family, so doc-level ids keep `F-W25EF-REV-*` verbatim
while the defect pin fns ride `w25enf` (the w25efd
eventfd precedent).

## EXPECTED-RED defect pins

kernel/tests/r01a-host/src/r_rev_w25_enosys_frontier.rs --
each asserts the FIXED state and is RED until a corr lane
lands:

- `defect_M_w25enf_rev1_census_misbucket` (F-1): the
  thirteen rows carry their true classes (26/167/259 ->
  present-uncalled; 134/156/177/180/181/182/205/211/214/
  215 -> -ENOSYS), the totals read 105/104, and the
  "one genuine covered-uncalled gap" claim is gone.
- `defect_m_w25enf_rev2_nr202_omits_futex` (F-2): the
  nr-202 row's measured() names `futex`.
- `defect_m_w25enf_rev3_listmount_bogus_cell` (F-3): the
  recorded 458 bogus cell is -14, or the arg shape
  yielding -22 is disclosed.
- `defect_n_w25enf_rev4_stub_bindings` (F-4): the stub
  prose names the correct upstream nrs.

F-5 is doc-level only (its fix is a provenance
disclosure, not a pin-able literal).

## Per-check table

| dispatch check | result |
|----------------|--------|
| 1. per-nr verdicts + kallsyms absence | PASS guest side; F-3 on the host-side 458 bogus cell |
| 2. carrier proof recount | PASS -- 16/16 singleton marks in order, ledger verbatim |
| 3. census honesty | F-1 (13 mis-bucketed rows + wrong totals), F-2 (202 underclaim); zero overclaim |
| 4. wire/leg integrity | PASS -- graft verbatim, arm honest, single writer, ordering held |
| 5. fence 213 / band 3840..4096 +43 | PASS -- ELF sha byte-exact, arithmetic re-derived |

## Records

- Review doc: docs/tracku/reviews/w25-enosys-frontier.md (this file)
- Pins: kernel/tests/r01a-host/src/r_rev_w25_enosys_frontier.rs
  (8 green re-derivation pins + 4 expected-red defect pins)
- Evidence: kernel/logs/rev-w25-enosys-frontier/ --
  host-probe.log/.c + host-probe2.c (own re-probe +
  arg-shape study), kallsyms-rederiv.log (raw
  re-extraction), mark-recount.log, census-rederiv.log
  (full-matrix diff + authority re-classification),
  elf-measure.txt (FEATURED rebuild + page-span),
  pack-rederiv.log
- TRACK-U +1 END row `| w25-enosys-frontier-rev |`;
  lib.rs x3 (sorted MODS + pair-adjacent ROWS after
  `| w25-enosys-frontier |` + END decl); .gitignore
  negations `!kernel/logs/rev-w25-enosys-frontier/
  **/*.{log,txt}` + `!kernel/logs/solo-integration/
  rev-w25-enosys-frontier.cmd.txt`; sidecar
  kernel/logs/solo-integration/rev-w25-enosys-frontier.
  cmd.txt. ZERO production bytes.

## Corrective addendum (corr-w25-enosys-frontier)

Append-only closure record; the findings text above is
unmodified. Lane `corr-w25-enosys-frontier` branched off
wave1/integration tip 686bc6b02; all heals are RECORD/DOC
bytes (lane doc + host-probe.log + impl-sidecar annotation);
closure record docs/tracku/CORR_W25_ENOSYS_FRONTIER.md.

| id | status | closure |
|----|--------|---------|
| F-W25EF-REV-1 | CLOSED | Thirteen census rows re-bucketed on the lane doc: 26/167/259 -> present-uncalled(6.6) (real doors), the ten NI stubs -> -ENOSYS(6.6); totals corrected to 254/105/104; prose names all four real uncalled doors. |
| F-W25EF-REV-2 | CLOSED | nr 202 cell now reads measured(futex/futex_waitv/pt/userfaultfd); method prose carries the define-scan limitation caveat (included-header defines + literal-nr callers). |
| F-W25EF-REV-3 | CLOSED | host-probe.log nr=458 line annotated in place: recorded -22 is the non-~0 usize shape; usize=~0 trips copyin first -> -14 (this review's re-probe). Original triplet kept verbatim. |
| F-W25EF-REV-4 | CLOSED | Stub prose rebinds all sixteen NI names to upstream v6.6 nrs (uselib 134 .. vserver 236) and adds the five missed stubs; mirrored in the impl-sidecar annotation. |
| F-W25EF-REV-5 | CLOSED | Pack sha256 provenance disclosed as toolchain-bound (unversioned host gcc), deterministic per-toolchain -- lane doc Corrections section + impl-sidecar annotation. |

Defect pins: defect_M_w25enf_rev1_census_misbucket,
defect_m_w25enf_rev2_nr202_omits_futex,
defect_m_w25enf_rev3_listmount_bogus_cell,
defect_n_w25enf_rev4_stub_bindings -- all four flip
red->green under `cargo test --lib r_rev_w25_enosys_frontier`
(12/12); F-5 is doc-level only per this review.
