# CORR-W25-ENOSYS-FRONTIER -- corrective record

Lane `corr-w25-enosys-frontier`, branched off `origin/wave1/integration`
tip `686bc6b02` (the rev-w25-enosys-frontier merge `407a935ad` rode in
one commit earlier; the review already merged, so this lane branched
directly off the integration tip -- no fuse needed). Closes the five
findings of `docs/tracku/reviews/w25-enosys-frontier.md`
(F-W25EF-REV-1..5, REVISE 0C/1M/2m/2nn). RECORD/DOC heals ONLY --
zero kernel/src, shared, libveridian, vmm_smoke, init, tools, pm,
bootloader, crates, or `init/src/loader.rs` bytes; zero edits to the
review pin file `kernel/tests/r01a-host/src/r_rev_w25_enosys_frontier.rs`,
zero edits to the impl pin file `r_w25_enosys_frontier.rs`, and zero
edits to the review doc's findings text. Every `defect_*` pin asserts
its FIXED state and flips green through these heals; F-5 is doc-level
only (a provenance disclosure, not a pin-able literal) per the review.

## F-W25EF-REV-1 (M): census mis-bucketed thirteen rows + wrong totals

Finding: the nr->lane matrix in `docs/tracku/W25_ENOSYS_FRONTIER.md`
marked 26 msync / 167 swapon / 259 mknodat `-ENOSYS(6.6)` though all
three are real implemented 6.6 doors (tbl sys_* entry + __x64_sys_*
name present in the committed vmlinux), and marked
134/156/177/180/181/182/205/211/214/215 `present-uncalled(6.6)` though
all ten are NI stubs (runtime -38; seven of ten have their __x64_sys_*
name ABSENT from the guest's own kallsyms -- mislabeled even by the
lane's own name-presence method). Totals read 254/98/111 and the prose
called 438 the corpus's single real covered-uncalled gap.

Heal: the thirteen rows carry their true classes -- 26/167/259 moved
to `present-uncalled(6.6)` (real covered-uncalled doors) and the ten
NI stubs moved to `-ENOSYS(6.6)`; the totals line now reads
`Totals: 254 measured / 105 -ENOSYS(6.6) / 104 present-uncalled(6.6).`;
the prose names all four real uncovered doors (26 msync, 167 swapon,
259 mknodat, 438 pidfd_getfd) instead of the falsified single-gap
claim. The same correction is annotated on the impl sidecar's CENSUS
block and itemized in the doc's `## Corrections` section.

Needle: `defect_M_w25enf_rev1_census_misbucket` -- no
`| 26 | -ENOSYS(6.6) |` / `| 167 | -ENOSYS(6.6) |` /
`| 259 | -ENOSYS(6.6) |` row survives; no
`| <nr> | present-uncalled(6.6) |` for the ten stub nrs; the doc
carries `105 -ENOSYS` + `104 present-uncalled`; the single-gap claim
literal is gone.

## F-W25EF-REV-2 (m): nr 202 measured() omits `futex`

Finding: nr 202's census cell credited `futex_waitv/pt/userfaultfd`
but not `futex` -- w25-futex-init.c calls nr 202 via W25_SYS_futex at
15+ sites, and the define lives in the included w25-pt-uart.h:71, so
the define-scan credited pt only; literal-nr callers
(w25-madvise-uart.h:107 / w25-mremap-uart.h:99 issuing
w25_sc2(11,..)) escape attribution the same way.

Heal: the row now reads `| 202 | measured(futex/futex_waitv/pt/userfaultfd) |`
(futex credited alphabetically inside the sorted list), and the doc's
method prose carries a caveat line naming the define-scan limitation
(included-header defines + literal-nr callers under-credit). The
prior cell is preserved verbatim inside the `## Corrections` section
so the frozen `census_zero_overclaim_and_coverage` pin's quoted
literal still resolves.

Needle: `defect_m_w25enf_rev2_nr202_omits_futex` -- the `| 202 |`
row's first measured() list splits a bare `futex` token.

## F-W25EF-REV-3 (m): host-probe.log nr=458 bogus cell

Finding: `kernel/logs/w25-enosys-frontier/host-probe.log` records
`nr=458 listmount valid=-22 bogus=-22 null=-14`; the review's raw-asm
re-probe on the same 6.8.0-1061-aws host returns bogus=-14
deterministically -- arg-shape dependent (usize=~0 hits the copyin
bound before the flags mask check; other usize values give -22).

Heal: annotation, not rewrite -- the recorded -22 is arg-shape
disclosed in place on the nr=458 line: the logged shape reaches the
flags mask (-22); usize=~0 trips the copyin bound first (-14), which
is what the review's re-probe measured. The original recorded triplet
stays verbatim (the review's `host_probe_rederivation_recorded` pin
reads it).

Needle: `defect_m_w25enf_rev3_listmount_bogus_cell` -- the first
nr=458 line carries `usize` (the arg-shape disclosure).

## F-W25EF-REV-4 (n): stub-prose nr bindings

Finding: the doc's stub-list prose misbound six of eleven nr->name
pairs -- uselib "26" (real 134), query_module "167" (real 178),
get_kernel_syms "178" (real 177), getpmsg "188" (real 181),
putpmsg "189" (real 182), nfsservctl "259" (real 180) -- and missed
_sysctl 156, set_thread_area 205, get_thread_area 211,
epoll_ctl_old 214, epoll_wait_old 215 entirely. This was the F-1
root cause.

Heal: the method prose now binds every NI name to its upstream v6.6
`syscall_64.tbl` nr, sorted by nr: uselib 134, _sysctl 156,
create_module 174, get_kernel_syms 177, query_module 178,
nfsservctl 180, getpmsg 181, putpmsg 182, afs_syscall 183,
tuxcall 184, security 185, set_thread_area 205, get_thread_area 211,
epoll_ctl_old 214, epoll_wait_old 215, vserver 236. The corrected
list is mirrored in the impl sidecar's corr annotation block.

Needle: `defect_n_w25enf_rev4_stub_bindings` -- the doc contains
`uselib 134`, `query_module 178`, `get_kernel_syms 177`,
`getpmsg 181`, `putpmsg 182`, `nfsservctl 180`.

## F-W25EF-REV-5 (nn): pack sha256 toolchain provenance

Finding: the impl sidecar records pack sha256 a405f551.. x2
(deterministic on the lane box); a verbatim re-pack on the review box
yields 038a4273.. x2 -- /init 10712 bytes and the member list
identical, so the identity claim holds but byte-provenance is
toolchain-bound (unversioned host gcc).

Heal: provenance disclosures added -- the lane doc's `## Corrections`
section notes the sha256 is deterministic PER-TOOLCHAIN (unversioned
host gcc), and the impl sidecar carries a
`CORR-W25-ENOSYS-FRONTIER ANNOTATION` block recording the same beside
the original sha line. Doc-level only; no defect pin exists for F-5.

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/r_rev_w25_enosys_frontier.rs`
  -- the defect pins assert FIXED states and flip green only via the
  heals.
- Zero edits to `kernel/tests/r01a-host/src/r_w25_enosys_frontier.rs`
  -- the impl pin file is untouched (the dispatch bound heals to the
  defect pins' requirements, which are all record surfaces).
- Zero edits to the review doc's findings -- closure lives in this
  record and the append-only `## Corrective addendum
  (corr-w25-enosys-frontier)` on `docs/tracku/reviews/
  w25-enosys-frontier.md`.
- All heals are record/doc bytes: thirteen census rows + totals +
  stub-list prose + the four-doors claim + nr 202 cell + method
  caveat + `## Corrections` section in the lane doc; one arg-shape
  annotation on host-probe.log's nr=458 line; one annotation block
  on the impl sidecar.
- ZERO production bytes: no kernel/src, shared, libveridian,
  vmm_smoke, init, tools, pm, bootloader, crates, or
  init/src/loader.rs changes.
- Bookkeeping: TRACK-U +1 END row `| w25-enosys-frontier-corr |`;
  lib.rs x1 sorted ROWS insert `| w25-enosys-frontier-corr |`
  pair-adjacent after the rev row (no new mod -- the rev pins are
  the assertions); `.gitignore` +1 negation
  `!kernel/logs/corr-w25-enosys-frontier/**/*.{log,txt}` + sidecar
  negation; evidence `kernel/logs/corr-w25-enosys-frontier/`;
  sidecar `kernel/logs/solo-integration/corr-w25-enosys-frontier.cmd.txt`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=/tmp/host-target cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_rev_w25_enosys_frontier`
  -- 12/12 green (4 defect pins flipped, 8 re-derivation +
  bookkeeping pins stay green).
- `bash tools/check-abi-freeze.sh` PASS.
- US-ASCII on all authored surfaces.
- Verbatim tails in
  `kernel/logs/solo-integration/corr-w25-enosys-frontier.cmd.txt`;
  evidence under `kernel/logs/corr-w25-enosys-frontier/`.
