# W20 PDPTR Shadow -- the reload-on-entry census and the entry-check verdict

Lane `w20-pdptr-shadow` (impl, feat/w20-pdptr-shadow off
origin/wave1/integration). Task: the question
w19-reset-trampoline parked -- with EPT armed, does our
guest-state machinery shadow the four PDPTEs (CR3-referenced) in
a way that goes stale across the guest's own CR3/CR0/CR4/EFER
writes, and does a stale-PDPTE walk produce the wrong-physical
#PF that then escalates to triple?

Verdict: **STALE, LOAD-BEARING, FIXED at the true layer** --
the VMCS PDPTR fields were authored once by the w4 CR-access
arm and never re-checked; at the trampoline wedge they still
carried the boot-time synthetic value while the PDPT at the
landed CR3 held different bytes. The fix is the HW re-check
emulated at its true layer: on every PAE-active VM entry the
run arm refreshes the four fields from guest memory at
`CR3 & !0x1F` through the EPT. The composed entry then reports
the honest verdict for this guest's tables -- `0x80000021`
(VM-entry failure) -- and the leg bounds the sustained streak
(`w20 bound: entry-check fail`) since no guest-visible event
exists for it.

## What hardware does (the semantics named)

SDM 26.3.2.4: when PAE paging is active on VM entry
(CR0.PG=1, CR4.PAE=1, IA32_EFER.LME=0), the processor loads the
four PDPTEs into non-architectural registers before entry. With
EPT enabled the PDPTEs come from the VMCS guest PDPTR fields
(0x280a..0x2810); with EPT disabled they are read from guest
memory at CR3&~0x1F. Either way the loaded values are checked
against the PDPTE reserved-bit mask (SDM 26.3.1.6 -- bits [2:1]
must be clear, among others) and an illegal PDPTE fails the
entry, not the walk. On a nested carrier, L0 composes vmcs02
from our vmcs12: the fields we author are the values the
composed entry consumes -- they are load-bearing, not advisory.

## What the model did today

The only PDPTR write site in the kernel is the w4 CR-access arm
in `vmxrun.rs`: on a guest `mov cr0` that turns paging on with
PAE set, it synthesizes a one-entry PDPT (`pdpte = pd_base | 1`)
and writes PDPTR0 plus zeroes PDPTR1..3 -- a bootstrap
convenience for the paging-on window. `emulate_cr0_write`,
`apply_sregs_to_vmcs`, the MSR door, and every later CR3/CR4
write path leave the fields untouched. CR3-target exits are not
armed at all (cr3-target-count 0), so a guest `mov cr3` runs
native and is never observed.

So the answer to the root question's three options:

- (a) yes -- the shadow goes stale across the guest's CR3 /CR0
  /CR4 /EFER writes;
- (b) no -- nothing emulates the HW re-check;
- (c) yes -- the stale-but-legal PDPTE was what let the w19
  fetch walk run wrong-physical and cascade to triple.

## The probe (pre-fix divergence census)

`kernel/logs/w20-pdptr-shadow/carrier-probe.host-smp1-m768.log`
-- same Alpine-6.6.14 payload + sysrq-c panic -> panic_timeout ->
machine_restart path as w19 (the reboot blob at ~0x9a000 writes
EFER=0 via `wrmsr` while CR0.PG=1, dropping LMA with PAE still
set). Pre-entry census at each PAE-active entry:

```
[HYP] w20 pdptr n=0 cr0=0x80050033 cr3=0x9c000 cr4=0x1126b0 efer=0x0 rip=0x9a09b
[HYP] w20 pdptr sh=[0x2a49001,0x0,0x0,0x0] fr=[0x2e00067,0x0,0x0,0x0]
```

`sh` = VMCS field values (the w4 arm's boot-era write);
`fr` = the PDPT read fresh through the EPT at CR3&!0x1F.
Divergence is direct evidence of staleness: the field carried
`0x2a49001` (a legal PDPTE: present bit only) while guest
memory held `0x2e00067` (the guest's real entry -- its PML4[0]
flags shape, illegal as a PDPTE: bits [2:1] set). The
stale-legal field is exactly why the pre-fix composed entry
passed the HW check, let the fetch walk a chain the guest's
tables do not describe, and landed the w19 #PF -> cascade ->
triple.

Only one PAE-active entry occurs per boot (one per wedge
cycle) -- three census events (n=0/1/2) over the probe run's
three boots (the initial boot plus the two `w17r reset
commit` generations; the third triple hits `w19 bound:
triple past reset door` and ends the run). The guest reaches
PAE only on its broken reboot path, which is itself
architecturally unreachable on real HW (see Residual bound).

## The fix

`kernel/src/arch/x86_64/vmxrun.rs`, in the run arm immediately
before the entry: on every entry where `CR0.PG && CR4.PAE &&
!EFER.LME` (the SDM PAE predicate), read the four PDPT entries
at `CR3 & !0x1F` through the EPT and write them into the VMCS
PDPTR fields when they diverge. This is the EPT=0 reload rule
applied to the shadow we must maintain -- the fields become a
faithful copy of the guest's PDPT, so a guest register write
can never carry a stale walk into the composed entry. rl=2
records either failure arm: a PDPT read miss through the EPT
(the write is skipped) or a failed chained vmwrite -- an
earlier field may already have been refreshed there, leaving
a partial write (the next entry retries because `sh != frv`
re-triggers the refresh). The census print (bounded to 64
entries) records cr0 / cr3 / cr4 / efer / rip and the
fresh-vs-shadow pair at each PAE-active entry.

`vmm_smoke/src/linux_leg.rs`: the W7 flap-exit arm
(`p0 == 0x8000_0021`, resume without counting) gains a streak
bound -- a flap exit that persists is not a flap but the
guest-state check's terminal verdict, and no guest event exists
for it, so the leg stops at `w20 bound: entry-check fail n=64`
rather than storming on a dead entry image.

`init/src/loader.rs`: `stage_span` for the vmm spec re-aimed
3888..4001 -> 3888..4002 -- the bound arm grew the built ELF
one staging page (demand 114 = 97 PT_LOAD + 16 stack + DDENV,
inside the same fence headroom 4002..4096).

## The fixed run

`kernel/logs/w20-pdptr-shadow/carrier-release.host-smp1-m768.log`:

```
[vmm_smoke] w8 msr w0xc0000080=0x0          # guest wrmsr EFER <- 0 under PG
[HYP] vmcs guest sregs: 1 door fields applied
[HYP] w20 pdptr n=0 cr0=0x80050033 cr3=0x9c000 cr4=0x1126b0 efer=0x0 rip=0x9a09b
[HYP] w20 pdptr sh=[0x2a49001,0x0,0x0,0x0] fr=[0x2e00067,0x0,0x0,0x0] rl=1
[HYP] VM-exit reason=0x80000021 qual=0x2 rip=0x9a09b -> stop
```

`rl=1` at n=0: the stale pair is detected and refreshed live.
The very next composed entry returns `0x80000021` -- the entry
fails the PDPTE reserved-bit check because the guest's real
`0x2e00067` is illegal as a PDPTE. Every subsequent entry
reports `sh==fr` (rl=0) and fails identically at frozen
rip=0x9a09b until the streak bound lands. Two load-bearing
proofs in one line: before the fix the stale field produced the
wrong-physical walk; after it, the same authored fields produce
the HW check's verdict -- the fields are the composed entry's
PDPTE source either way.

The wedge itself is unchanged in kind -- this guest state can
never be entered -- only its surface changes from a
guest-visible #PF chain (stale-legal PDPTE, wrong-physical
walk) to the hypervisor-visible entry check (fresh-illegal
PDPTE, honest verdict), which is what real hardware would
produce for the same composed state on a bare-metal carrier
(SDM 26.3.1.6).

One consequence of that surface change is named plainly: the
w19 reset-door evidence chain retires by design on this
path. The fixed run's `w17r done` reads `reqs=0 ...
commit=0` where the probe run carried `reqs=2 commit=2
gen=2` -- the door's triple stimulus was the defect's own
symptom (the stale-legal shadow let the wrong-physical fetch
walk cascade into the triple that fed the door), so with the
entry check now honest no reset request ever arrives. The
door's machinery is unchanged and still fires for any
legal-path reset; the drop is the intended outcome of the
fix, not a regression.

## Residual bound (named, honest)

The guest's transition is itself architecturally impossible on
real hardware: SDM requires a WRMSR to IA32_EFER that modifies
LME while CR0.PG=1 to raise #GP(0). Our model admits the write
through the MSR door (the leg forwards `VCPU_SREG_EFER` blindly)
and through `emulate_cr0_write`'s permissive LMA bookkeeping, so
the impossible state composes at all. That permissiveness is
the true upstream source: it is leg/door-scope legality
emulation, not PDPTR machinery, and it is this lane's named
residual -- fixing it is a separate door-semantics lane. A
secondary residual: `w19_walk3`'s fresh PDPT read reports
`np` for rip=0x9a09b either way -- the guest's CR3 page is a
4-level root, so a 3-level PDPT re-interpretation never
resolves the fetch; the #PF is real for the impossible state
regardless of shadow contents.

Also named: the reload reads the PDPT through the EPT on every
PAE-active entry -- the same work real hardware does at that
site; entries where EPT translation of the PDPT itself fails
record rl=2 and keep the prior fields; a failed chained
vmwrite is the other rl=2 arm -- part of the four-field write
may already have landed, leaving a mixed (partial) shadow
that self-heals on the next entry because `sh != frv`
re-triggers the refresh. Either arm matches the
hypervisor's obligation to not fabricate guest state.

## Scope

`kernel/src/arch/x86_64/vmxrun.rs` (the reload-on-entry block +
bounded census print, one site, on a proven defect) +
`vmm_smoke/src/linux_leg.rs` (w20_efail_streak bound inside the
existing W7 arm) + `init/src/loader.rs` (stage_span re-aim
only) + tests/docs/bookkeeping. Zero shared/ bytes, zero ABI
drift.

Evidence files:

- `kernel/logs/w20-pdptr-shadow/carrier-probe.host-smp1-m768.log`
  -- pre-fix divergence census + the w19 #PF/triple tail.
- `kernel/logs/w20-pdptr-shadow/carrier-release.host-smp1-m768.log`
  -- the reload decision (rl=1 on the stale pair, rl=0 once
  converged) + the composed entry-check verdict + the named
  bound.
- `kernel/logs/solo-integration/w20-pdptr-shadow.cmd.txt` --
  sidecar.
- `kernel/tests/r01a-host/src/r_w20_pdptr_shadow.rs` -- pins.
