# REVIEW: w20-pdptr-shadow (hostile independent review)

Lane: `rev-w20-pdptr-shadow` (branch `rev/w20-pdptr-shadow`)
Subject: `feat/w20-pdptr-shadow`, PR #279, merged at `53fe01341`
into `wave1/integration`.
Docs under review: `docs/tracku/W20_PDPTR_SHADOW.md`, the
`| w20-pdptr-shadow |` TRACK-U row, sidecar
`kernel/logs/solo-integration/w20-pdptr-shadow.cmd.txt`, pin
file `kernel/tests/r01a-host/src/r_w20_pdptr_shadow.rs`, and
the `kernel/src`/`vmm_smoke`/`init` diff.
Canonical artifacts under review (both re-derived verbatim):
`kernel/logs/w20-pdptr-shadow/carrier-probe.host-smp1-m768.log`
(sha256 `9b98f686db1cf3ff`, 133,270 lines -- pre-fix census
build) and
`kernel/logs/w20-pdptr-shadow/carrier-release.host-smp1-m768.log`
(sha256 `e528939f70a44c0f`, 48,243 lines -- fixed carrier run).
Scope: read-only on production files and lane files; every
claim re-derived independently from source and committed
artifacts.

## Verdict: REVISE -- 0 critical / 0 major / 1 minor / 2 notes

The mechanism claim itself is SOUND and re-derives in full.
The VMCS guest PDPTR fields really are the hypervisor-authored
shadow the composed entry consumes under EPT (SDM 26.3.2.4):
real hardware reloads the four PDPTEs into the fields on every
VM entry where PAE paging is active (`CR0.PG && CR4.PAE &&
!IA32_EFER.LME`), and this model let them go stale across
guest CR3/CR0/CR4/EFER writes. The probe log carries the
stale-vs-fresh divergence verbatim at the claimed site
(`sh=[0x2a49001,...]` legal-shaped vs `fr=[0x2e00067,...]`
reserved-bit-illegal, bits [2:1] set), the fix lands the
reload at the architecturally right point (inside `vcpu_run`,
the sole VM-entry path, after every guest-state write and
before the entry asm), and the fixed run reports the honest
hardware verdict `0x80000021` exactly 64 times before the leg
bounds the sustained streak and tears down cleanly. The A/B
proof is airtight: identical guest state, stale shadow -> zero
entry-check exits in the probe run -> fresh shadow -> 64
consecutive `p0=0x80000021` exits. Charges are narration
defects only: one miscounted per-boot entry claim, one rl=2
label that omits the vmwrite-failure cause, one unstated
consequence (the w19 reset-door chain retires by design on
this path -- `reqs=0 commit=0` in the fixed run).

## Verified claims (independent re-derivation)

### C-1 SDM 26.3.2.4 reload semantics are real and the fix is at the right point -- SOUND

SDM vol3 26.3.2.4 ("Loading Page-Directory-Pointer-Table
Entries"): on VM entry, if PAE paging is active
(`CR0.PG=1 && CR4.PAE=1 && IA32_EFER.LME=0`), the logical
processor loads the four PDPTEs into the VMCS guest PDPTR
fields -- from those fields' prior contents when EPT is on
(the fields ARE the PDPTE source under EPT; the check is what
the "shadow" naming refers to), from memory at `CR3` when EPT
is off. 26.3.1.6 applies MOV-CR3 reserved-bit checks to those
PDPTEs; an illegal PDPTE fails the entry. The lane's predicate
in `vmxrun.rs` is the exact SDM predicate:

    let pae_active = cr0_l & 0x8000_0000 != 0   // CR0.PG
        && cr4_l & 0x20 != 0                    // CR4.PAE
        && efer_l & 0x100 == 0;                 // !EFER.LME (bit 8)

Placement verified: the block sits inside `vcpu_run`
(`vmxrun.rs` ~line 858), after the `[HYP] VM-entry` print and
before the W16 CR2-restore + `vmlaunch_entry`/`vmresume_entry`
asm -- i.e., the last guest-state mutation before the entry
instruction, which is exactly "before first walk use, after
guest CR writes": every guest CR write lands during the
preceding exit's handling, so all door-writes are already in
the VMCS when the block reads them. `vcpu_run` is the sole
entry path (`vm.rs:2153` is the only caller of
vmlaunch/vmresume) and `ensure_current_vmcs` precedes the
block. `caps.ept` is required to reach `vcpu_run`, so the EPT
translation used for the fresh read is always armed on this
path. The w4 CR-access arm (~line 1100) remains the only
other PDPTR writer -- pre-fix it was also the only one, which
is the staleness the probe proves.

### C-2 The stale-vs-fresh divergence, verbatim at the claimed site -- SOUND

Probe log (census-only build) carries both values verbatim,
three times, at the wedge RIP:

    47644 [HYP] w20 pdptr n=0 cr0=0x80050033 cr3=0x9c000
          cr4=0x1126b0 efer=0x0 rip=0x9a09b
    47645 [HYP] w20 pdptr sh=[0x2a49001,0x0,0x0,0x0]
          fr=[0x2e00067,0x0,0x0,0x0]
    90556/90557, 133232/133233 -- identical pairs (n=1, n=2)

`sh=[0x2a49001,0,0,0]` is the w4 arm's boot-era write
(PDPTR0=`pd_base|1`, PDPTR1..3=0); `fr=[0x2e00067,0,0,0]` is
the fresh EPT read at `CR3 & !0x1F` = `0x9c000`. The
divergence location is the claimed site -- each event lands
within ~10 lines of that boot's `w19 dlvry v=0xe -> triple`
(47653, 90562, 133237). `efer=0x0` with `cr0.PG`+`cr4.PAE` set
is the impossible state admitted by the door (see C-5).

### C-3 The 0x80000021 honest-verdict claim -- SOUND

Fixed run: the first PAE-active entry refreshes the fields
(`rl=1` at :47638, `sh` then reads `0x2e00067` thereafter,
`rl=0`), and the composed entry now fails the guest-state
check: exactly 64 consecutive `[vmm_smoke] w4 exit 15
p0=0x80000021` exits (15 = `VCPU_RUN_EXIT_UNKNOWN`), then
`w20 bound: entry-check fail n=64` (:48210) and clean
teardown (`exits=8530`, all `done:` tallies). The reserved-bit
analysis re-derives arithmetically: `0x2a49001` has bits [2:1]
clear (legal-shaped PDPTE: present + a pd base), `0x2e00067`
has bits [2:1] set -- reserved in a PDPTE per SDM 26.3.1.6 --
so PDPTR0 is the illegal field. The A/B is the load-bearing
proof: the probe run (same guest state, stale shadow) contains
ZERO `0x80000021` exits; the fixed run contains 64 and nothing
else on that vector.

### C-4 w20_efail_streak=64 actually bounds -- SOUND

`linux_leg.rs`: `w20_efail_streak` is a plain u64; in the W7
flap arm (`exit == VCPU_RUN_EXIT_UNKNOWN && p0 ==
0x8000_0021`) it increments and breaks the run loop at `>= 64`
after printing the named bound line; the `w20_efail_streak =
0` reset sits before `exits += 1`, so EVERY non-flap Ok exit
clears it -- the bound fires only on a SUSTAINED storm, and a
guest that recovers between flaps is never counted against.
The Err arm breaks independently. Verified live: 64 flap
markers, bound at n=64, teardown normal. 64 is an honest
bound, not an arbitrary one: a persistent entry-check failure
has no guest-visible event to drain, so unbounded storming is
pure waste; the name (`w20 bound: entry-check fail`) says
exactly what happened.

### C-5 Residual naming is honest -- SOUND

The named residual: the MSR door-write model forwards guest
EFER writes verbatim (`vcpu_sreg_write(vcpu_cptr,
VCPU_SREG_EFER, p1)` in `linux_leg.rs` -- no #GP check), and
`sreg_effective` in `vmx.rs` composes `lma = EFER.LMA if
(LME && CR0.PG)` -- so a door write of EFER=0 while PG+PAE are
set lands the architecturally impossible state LMA=0,PG=1,
PAE=1 that real hardware would #GP on the WRMSR. Verified in
code (verbatim forward, no fault path) and in the probe log
(`efer=0x0` with PG+PAE set). The doc names it the "true
upstream source" of the impossible state -- accurate: the fix
correctly treats the symptom (stale shadow) and honestly
declines to repair the door.

### C-6 Zero-regression -- SOUND, with one named consequence

Gating: the reload is gated on `pae_active` alone -- non-PAE
entries pay three vmreads + a branch and no mutation; the
real-mode/legacy boot path is untouched. The w19 reset door is
structurally intact: probe (pre-fix) still shows
`reqs=2 ... commit=2 ... gen=2` -- the chain works whenever
the entry passes. On THIS path the chain retires by design:
the fixed run's `w17r done` reads `reqs=0 ... commit=0` --
the triple that fed the door was the defect's own symptom
(stale-legal shadow -> wrong-physical walk -> #PF -> cascade
-> triple); with the entry check now honest, the guest never
reaches it. Not a regression: the door's machinery is
unchanged and still functions for any legal-path reset.

### C-7 Diff scope -- SOUND

Merge-range diff on production paths lists exactly the three
owned files: `kernel/src/arch/x86_64/vmxrun.rs` (the one-site
reload + bounded census), `vmm_smoke/src/linux_leg.rs`
(streak bound inside the existing W7 arm), `init/src/loader.rs`
(stage_span re-aim: comment block + `limit: 4002`; measured
ELF demand 97 PT_LOAD + 16 stack + 1 DDENV = 114 re-derived
with the carrier link flags). Zero `shared/` bytes; abi-freeze
PASS. The impl pin file's 5/5 tests re-ran green on this
worktree's real suite pass. Both committed logs' sha256s and
line counts re-derived verbatim (above). All authored lanes
US-ASCII.

## Findings

**F-W20PS-REV-1 (m) -- "two PAE-active entries per boot" is
wrong.** `docs/tracku/W20_PDPTR_SHADOW.md` :82 says "Only two
PAE-active entries occur per boot (one per wedge cycle)". The
committed probe census carries exactly ONE PAE-active entry
per wedge cycle: three events total (n=0/1/2) over the run's
three boots (initial + two `w17r reset commit` generations;
the third triple hits `w19 bound: triple past reset door` and
ends the run). The parenthetical is right; the count is wrong,
and the two clauses contradict each other (one wedge cycle per
boot at one entry each cannot yield two). Corrected state: the
doc says ONE PAE-active entry per boot (one per wedge cycle),
three over the probe run -- or drops the count.

**F-W20PS-REV-2 (n) -- rl=2 label omits the vmwrite-failure
cause.** The code comment (:894), the doc (:97, :165), and the
pin text all name rl=2 only as "a PDPT read missed through the
EPT (write skipped)". The code also records rl=2 when the
chained `vmwrite_field` fails (`rl = if wr.is_ok() { 1 } else
{ 2 }`) -- in which case an earlier field may already have
been refreshed (mixed shadow; self-heals on the next entry
because `sh != frv` re-triggers the write). "keep the prior
fields" (:165) is then not strictly true. Benign -- failure is
recorded and the next entry retries -- but the label is
imprecise. Corrected state: rl=2 named for both causes (read
miss OR vmwrite failure, partial write possible, next-entry
retry).

**F-W20PS-REV-3 (n) -- the reqs=0 consequence is unstated.**
The doc says the wedge's surface "changes ... to the
hypervisor-visible entry check" but never states that the w19
reset-door evidence chain retires BY DESIGN on this path: the
fixed run's `w17r done: reqs=0 ... commit=0` follows directly
from the defect's own symptom disappearing (the door's triple
stimulus never arrives). A reader auditing the w19 chain sees
reqs drop 2->0 with no prose saying that is the intended
outcome. Corrected state: the doc names the consequence
explicitly (door machinery intact; this path's stimulus was
the defect's own symptom).

## Bounds

Review is read-only on production and lane files: no carrier
re-run (the committed probe + fixed logs are the canonical
artifacts and re-derive verbatim), no suite-expanding edits.
Hostility is against narration vs evidence, not against the
lane's existence.

## Deliverables

- This review doc +
  `kernel/tests/r01a-host/src/r_rev_w20_pdptr_shadow.rs`
  (green re-derivation pins for every SOUND claim + three
  `defect_*` expected-red pins asserting the corrected states
  + review bookkeeping)
- TRACK-U-NATIVE-USERLAND.md +1 END row `| w20-pdptr-shadow-rev |`
- lib.rs x3 (sorted MODS + sorted ROWS + END decl)
- `.gitignore` negation `!kernel/logs/rev-w20-pdptr-shadow/**/*.log`
- `kernel/logs/solo-integration/rev-w20-pdptr-shadow.cmd.txt`
- `docs/tracku/REV_W20_PDPTR_SHADOW.md`

## Findings ledger

| Finding | State | Corrected state pinned |
| --- | --- | --- |
| F-W20PS-REV-1 | OPEN | doc counts ONE PAE-active entry per boot (one per wedge cycle, three over the run) or drops the count -- `defect_m_w20ps_rev1_pae_entry_count` |
| F-W20PS-REV-2 | OPEN | rl=2 named for both causes (read miss OR vmwrite failure; partial write possible, self-heals next entry) -- `defect_n_w20ps_rev2_rl2_names_both_causes` |
| F-W20PS-REV-3 | OPEN | doc states the w19 reset-door chain retires by design on this path (`reqs=0 commit=0`) -- `defect_n_w20ps_rev3_reset_chain_retired` |

## Corrective addendum (corr-w20-pdptr-shadow)

All three findings are addressed on `corr/w20-pdptr-shadow`
(branched off the wave1/integration tip carrying this
review's merge `0cec8e385`, at `d4e33ac60`). Finding text
above is unchanged; each row names where the correction
landed. corr (w20-pdptr-shadow): this leg is doc-side plus
one comment -- every fix is a narration correction on the
pdptr-shadow lane's own docs and census naming
(`docs/tracku/W20_PDPTR_SHADOW.md` and the rl legend comment
in `kernel/src/arch/x86_64/vmxrun.rs`); zero behavioral code
change. No corrective carrier re-run is owed: all three
findings are narration defects, and the committed canonical
logs stay the runtime evidence (byte-identical under the
frozen pins).

| id | status | closure |
| --- | --- | --- |
| F-W20PS-REV-1 | CLOSED | `docs/tracku/W20_PDPTR_SHADOW.md` now counts ONE PAE-active entry per boot (one per wedge cycle) -- three census events (n=0/1/2) over the probe run's three boots (the initial boot plus the two `w17r reset commit` generations; the third triple hits `w19 bound: triple past reset door`). Re-derived in `corr_rev1`. |
| F-W20PS-REV-2 | CLOSED | rl=2 is named for both causes in the code comment (`vmxrun.rs`) and the doc: a PDPT read miss through the EPT (write skipped) OR a vmwrite failure partway through the four-field write (an earlier field may already have been refreshed -- a partial write; the next entry retries because `sh != frv` re-triggers). "keep the prior fields" is scoped to the read-miss arm. Re-derived in `corr_rev2`. |
| F-W20PS-REV-3 | CLOSED | the doc now states that the w19 reset-door evidence chain retires by design on this path: the fixed run's `w17r done: reqs=0 ... commit=0` follows the defect's own symptom disappearing (the door's triple stimulus never arrives; the door machinery is intact and still fires for legal-path resets). Re-derived in `corr_rev3`. |

Defect pins: `defect_m_w20ps_rev1_pae_entry_count`,
`defect_n_w20ps_rev2_rl2_names_both_causes`, and
`defect_n_w20ps_rev3_reset_chain_retired` assert the
corrected state and flip green on this branch with zero
edits to `r_rev_w20_pdptr_shadow.rs`. Addendum edits are
marked `corr (w20-pdptr-shadow):`.
