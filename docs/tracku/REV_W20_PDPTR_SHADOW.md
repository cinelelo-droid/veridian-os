# rev-w20-pdptr-shadow -- lane doc

Hostile independent review of `feat/w20-pdptr-shadow` (impl PR
#279, merged `53fe01341` into `wave1/integration`). Every
load-bearing claim was re-derived from the committed artifacts
-- the probe census log, the fixed carrier log, and the
`kernel/src`/`vmm_smoke`/`init` diff -- never from the impl
lane's narration.

## Verdict

**REVISE -- 0c/0M/1m/2n.**

The mechanism is SOUND: the VMCS guest PDPTR fields are the
shadow the composed entry consumes under EPT (SDM 26.3.2.4
reload semantics verified), they went stale across guest CR
writes exactly as claimed (`sh=[0x2a49001]` legal-shaped vs
`fr=[0x2e00067]` reserved-bit-illegal, verbatim in the probe
log at the wedge), the reload lands at the right point (sole
entry path, last mutation before the entry asm, PAE-only
gate), and the fixed run reports the honest HW verdict
`0x80000021` exactly 64 times before the streak bound fires.
The A/B is airtight: same guest state, zero entry-check exits
pre-fix vs 64 post-fix. Charges are narration defects only.

Report: `kernel/logs/rev-w20-pdptr-shadow/REVIEW-W20-PDPTR-SHADOW.md`
Pin file: `kernel/tests/r01a-host/src/r_rev_w20_pdptr_shadow.rs`
Sidecar: `kernel/logs/solo-integration/rev-w20-pdptr-shadow.cmd.txt`

## What re-derives SOUND

- SDM 26.3.2.4: PAE-paging predicate `CR0.PG && CR4.PAE &&
  !EFER.LME` matches the code bit-for-bit; placement is the
  last guest-state mutation before `vmlaunch_entry`/
  `vmresume_entry` inside `vcpu_run` (the sole entry path).
- Divergence verbatim: `sh=[0x2a49001,0x0,0x0,0x0]` vs
  `fr=[0x2e00067,0x0,0x0,0x0]` at `cr3=0x9c000
  rip=0x9a09b`, three census events (n=0/1/2), each ~10 lines
  ahead of its boot's `w19 dlvry v=0xe -> triple`.
- Verdict 0x80000021: rl=1 refresh at :47638 then 64
  consecutive `w4 exit 15 p0=0x80000021` and the named bound
  `w20 bound: entry-check fail n=64`; reserved-bit analysis
  recomputes (fresh sets bits [2:1], reserved in a PDPTE).
- Streak bound honest: sustained-only (`w20_efail_streak = 0`
  reaches every non-flap Ok exit), Err arm breaks
  independently, teardown clean.
- Residual honest: door forwards EFER verbatim
  (`vcpu_sreg_write(vcpu_cptr, VCPU_SREG_EFER, p1)`), no #GP;
  `sreg_effective` composes LMA=LME&&PG so the impossible
  state lands. Probe log carries `efer=0x0` with PG+PAE set.
- Zero-regression: reload gated on `pae_active` alone; the
  w19 door machinery is untouched and still carries
  `reqs=2 commit=2` pre-fix -- on this path it retires by
  design (fixed run `reqs=0 commit=0`; see F-W20PS-REV-3).
- Scope: merge-range diff on production roots lists only
  `vmxrun.rs` + `linux_leg.rs` + `init/src/loader.rs`
  (stage_span re-aim; ELF demand 114 re-derived with the
  carrier link flags). abi-freeze PASS; impl pins 5/5 green;
  both log sha256s re-derived verbatim.

## Findings

- **F-W20PS-REV-1 (m)**: doc :82 "Only two PAE-active entries
  occur per boot (one per wedge cycle)" -- the committed
  probe census carries ONE per wedge cycle (three events over
  three boots). Expected-red pin
  `defect_m_w20ps_rev1_pae_entry_count`.
- **F-W20PS-REV-2 (n)**: rl=2 named read-miss-only (code
  comment :894, doc :97/:165); the code also records rl=2 on
  a failed chained vmwrite where a partial write may have
  landed (self-heals next entry). Pin
  `defect_n_w20ps_rev2_rl2_names_both_causes`.
- **F-W20PS-REV-3 (n)**: doc never states that the w19
  reset-door chain retires by design on this path -- the
  fixed run's `reqs=0 commit=0` is unexplained in prose. Pin
  `defect_n_w20ps_rev3_reset_chain_retired`.
