# W15-SYSCALL-DELIVERY CORR -- corrective closure of
# rev-w15-syscall-delivery

Lane `corr/w15-syscall-delivery`. Closes all five findings of the
hostile review `rev-w15-syscall-delivery`
(`docs/reviews/REVIEW_W15_SYSCALL_DELIVERY.md` -- REVISE
0c/0M/1m/4n; review PR #201 of impl lane PR #200 @`80ec08cb8`,
reviewed at the rev head `ed7e19dbf`). Branched off the review
head and fused with the `wave1/integration` tip `52d048e41`
(union-merge: the exception-delivery lane's leg + tracker + decls
unioned; the w15 census tails carry the committed markers from
both sides, zero conflict-marker residue). Every `defect_*_w15sd_rev*`
pin flips green with zero edits to
`kernel/tests/r01a-host/src/r_rev_w15_syscall_delivery.rs` and zero
edits to the review doc's findings (append-only corrective
addendum).

## Per-finding closure

- **F-W15SD-REV-1 (m) -- the census RIP read no longer synthesizes
  rip=0.** `vmm_smoke/src/linux_leg.rs`: the census reads
  `let w15_rip = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP)` and the
  entire arm -- kernel-band latch, entry/return/inj
  classification, the site stores, `w15_prev_kernel`, and the
  inject-debit clear -- runs only under `if let Ok(w15_rip)`.
  A failed read classifies nothing, and because the flag clear
  lives inside the arm the debit stays armed for the next
  countable exit instead of being silently consumed. The three
  sibling-carried reads the exception-delivery fuse brought into
  the same file (`w15_exc_forensics`, the 64K-beat evidence, the
  `w15 excd` delivery line) take the same skip shape -- zero
  `unwrap_or(0)` RIP reads file-wide, so the frozen
  `r_rev_w15_init_runs::defect_n_w15ir_rev4` whole-file pin
  un-redds with the lane's own defect pin (verified in
  `corr_rev1_failed_rip_read_skips_the_census`, which also drives
  the arm's decision shape on Err vs Ok inputs).
- **F-W15SD-REV-2 (n) -- the record is named what it is.** The
  ADR, the lane doc, and both leg comments now say the
  kernel->user landing (any return instruction class) instead of
  the SYSRET-specific "RIP after sysret" phrasing / the
  `sysret-landing` token. The leg's hedged `sysret/iret`
  enumeration survives as the named instruction classes.
- **F-W15SD-REV-3 (n) -- table drops are counted.** The leg
  declares `let mut w15_site_ovf = 0u64`; each table's else-arm
  (`site_n == sites.len() && !sites.contains(&rip)`) does
  `w15_site_ovf += 1`, and the `w15 sys done:` close line prints
  `site_ovf=` after `rsites=`. `esites`/`rsites` stay honest caps
  at 8; a ninth+ distinct site counts instead of dropping silent
  (driven live in `corr_rev3_site_overflow_counted`: 10 distinct
  sites -> 8 stored + 2 counted).
- **F-W15SD-REV-4 (n) -- the reflect debit commits only on a
  committed inject.** The fault-reflect site is
  `if vm_inject_interrupt(vm_cptr, vec8).is_ok() { w15_inj_in_flight = true; }`
  -- the `let _ =` ignore is gone, so a rejected reflect cannot
  mark the next kernel landing injected. The inject population is
  unchanged (6 call reads, 6 commit sites, all gated per the
  review's own count formula).
- **F-W15SD-REV-5 (n) -- the ADR names the real hazard.** The
  motivation paragraph no longer claims `LSTAR=0` would have
  vectored guests into a null entry: the physical LSTAR stays at
  the host's own `syscall_entry` (programmed per-core in
  `syscall::init_core`, verified against
  `kernel/src/arch/x86_64/syscall.rs`), so a swallowed wrmsr would
  have dispatched the host's handler in guest context -- a
  confused host entry, not a null deref.

## Closure evidence

- `kernel/tests/r01a-host/src/r_corr_w15_syscall_delivery.rs`
  (new, 7 tests): per-finding re-derivations above +
  `corr_defect_pins_verbatim` (all five pin names present in the
  frozen review file, all five finding ids in the review doc, five
  CLOSED rows in the addendum) + `corr_bookkeeping` (TRACK-U END
  row, lib.rs END decl + sorted MODS/ROWS admits, corr doc +
  sidecar presence, US-ASCII on authored files).
- `docs/reviews/REVIEW_W15_SYSCALL_DELIVERY.md` -- append-only
  `## Corrective addendum (corr-w15-syscall-delivery)`; findings
  byte-stable.
- Sidecar `kernel/logs/solo-integration/corr-w15-syscall-delivery.cmd.txt`
  carries the gate verbatim tails and the EXPECTED-RED
  classification.
