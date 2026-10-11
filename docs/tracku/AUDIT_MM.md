# AUDIT_MM -- w25-audit-mm hostile deep static audit of kernel/src/mm/

Lane: `w25-audit-mm` (audit lane -- read code, mint findings, arm
defect pins; zero `kernel/src` bytes changed).
Base: `wave1-integration` tip `c7c29dac9` (fork point; pinned
`BASE` in the pin file).
Scope: `kernel/src/mm/` -- 10 files / 8_199 loc, every line read
cold: `mod.rs`, `address.rs`, `frame.rs`, `pmm.rs`, `tlb.rs`,
`tlb_protocol.rs`, `tlb_targets.rs`, `user_range.rs`, `usercopy.rs`,
`vmm.rs`.
Prior coverage honored (not re-minted): F-PC-*/F-PC-REV-*/
F-PC-CORR-REV-* (buddy coverage detector), F-VS-*/F-VSM-REV-*
(vspace/pmm-free/tlb ordering), F-TLB-*/F-FTLB-REV-* (shootdown
machinery), F-FER-*/F-FE-* (usercopy SMAP/doors), F-VMM-* (vspace
install/unmap journal), F-MM-1-* (the older mm audit era -- distinct
grammar).

## Verdict: 0c / 0M / 3m / 2n

| finding | sev | site | class |
| --- | --- | --- | --- |
| F-MM-1 | m | kernel/src/mm/frame.rs:57 | unchecked arithmetic / silent truncation |
| F-MM-2 | m | kernel/src/mm/address.rs:296,112 | unchecked arithmetic / silent truncation |
| F-MM-3 | m | kernel/src/mm/tlb.rs:541-543,768 | swallowed failure / door-contract divergence |
| F-MM-4 | n | kernel/src/mm/tlb.rs:432,442 vs :405-406 | RMW ordering / eviction-contract race |
| F-MM-5 | n | kernel/src/mm/address.rs:87,99,259 | unchecked arithmetic / silent wrap |

## Findings

### F-MM-1 (m) -- `PhysFrame::from_number` wraps `n * PAGE_SIZE` silently

`kernel/src/mm/frame.rs:57`:
`start: PhysAddr::new(n * PAGE_SIZE),`

`n * PAGE_SIZE` is a plain `u64` multiply: for `n > 2^52` it wraps
in release builds (panic in debug only), and `PhysAddr::new`'s own
`& 0x000F_FFFF_FFFF_FFFF` mask then truncates to 52 bits -- a double
silent wrap that maps a huge frame number onto a PLAUSIBLE low
physical page. Any caller handing an unbounded frame number (cap
arguments, BootInfo-derived spans, bitmap indices) can mint a
`PhysFrame` naming the wrong memory. Heal: `n.checked_mul(PAGE_SIZE)`
(Option/expect) before `PhysAddr::new`, or an explicit bound assert.

### F-MM-2 (m) -- direct-map conversions add/subtract unchecked

`kernel/src/mm/address.rs:296`:
`PhysAddr::new(self.0 - DIRECT_MAP_OFFSET)` (`VirtAddr::to_phys`)
`kernel/src/mm/address.rs:112`:
`VirtAddr::new_unchecked(self.0 + DIRECT_MAP_OFFSET)` (`PhysAddr::to_virt`)

`to_phys` underflows for any VA below the direct-map base (kernel
.text VA, user VA, garbage) -- in release it wraps to a near-u64::MAX
value that `PhysAddr::new` then masks to 52 bits: a plausible low
physical address, not a failure. The doc comment "Panics if the
address is not within the direct map region" never fires: these are
`const fn` with no checked arithmetic. `to_virt` is the mirror
(`self.0 + DIRECT_MAP_OFFSET` unchecked), and the file's own
`checked_to_virt` (:"D10-safe form for guest/device-influenced")
proves the checked convention exists -- the unchecked pair survives
as the trap. Heal: checked_add/checked_sub on both conversions
(expect-gated or Option), matching the checked_to_virt precedent.

### F-MM-3 (m) -- non-topology IPI send swallows `icr_wait_idle` timeout

`kernel/src/mm/tlb.rs:541-543` (inside
`unsafe fn send_tlb_shootdown_ipi_apic`):
```
            if !crate::arch::x86_64::smp::icr_wait_idle() {
                return;
            }
```
caller `kernel/src/mm/tlb.rs:768`:
`send_tlb_shootdown_ipi(TLB_INDEX_TO_APIC[cpu].load(Ordering::Acquire))`

In the default build (`r02b-i1-logical-topology` is NOT a default
feature, so the raw-APIC arm is live production), a wedged ICR
delivery bit drops the IPI via a bare `return;` on a `-> ()`
signature. The caller proceeds to `WaitingForAcks` anyway, burns the
ack deadline, and quarantines the REMOTE cpu -- a healthy target
evicted as if dead, repeatable once per target. The in-code comment
frames it as "fails honestly as TimedOut", but the honest outcome
would be a typed send error -- which is exactly what the
r02b-i1-logical-topology arm provides (`-> Result<(),
TlbShootdownError>` at :558-562, propagating the mid-loop send
failure). Cross-arm contract divergence on the same logical failure.
Heal: propagate a Result like the topology arm so a dropped send
fails the shootdown without punishing an un-IPI'd target.

### F-MM-4 (n) -- `unquarantine_tlb_cpu` clears the eviction record unconditionally

`kernel/src/mm/tlb.rs:432` `ONLINE_TLB_CPUS.fetch_or(bit)` -> flush ->
`:442` `QUARANTINED_TLB_CPUS.fetch_and(!bit)` `-> true`;
`mark_tlb_cpu_offline` at `:405-406` is `QUARANTINED|=bit` then
`ONLINE&=!bit`.

Interleave: unquarantine sets ONLINE (:432); a concurrent
ack-deadline `mark_tlb_cpu_offline` sets QUARANTINED and clears
ONLINE (:405-406); unquarantine's tail at :442 then clears the
mark's quarantine bit and returns `true`. Result: the CPU is
offline AND unquarantined -- the terminal-eviction record is erased.
`register_online_cpu_index`'s F-FTLB-REV-1 quarantine re-check then
passes, so the boot re-add path resurrects the CPU WITHOUT the CR3
flush only this door performs -- stale TLB state rejoins the target
masks. The invariant comment ("why ONLINE is set BEFORE the flush")
argues the flush direction, but nothing protects the mark-vs-clear
interleaving. Heal: gate the :442 clear on the CPU still being
ONLINE (re-check under a second RMW), or fold online/quarantine
into one CAS'd state word.

### F-MM-5 (n) -- align_up/align_up_to round up with unchecked adds

`kernel/src/mm/address.rs:87` `Self((self.0 + PAGE_SIZE - 1) &
!(PAGE_SIZE - 1))` (PhysAddr::align_up); `:99` `Self((self.0 +
align - 1) & !(align - 1))` (PhysAddr::align_up_to); `:259`
`Self::new((self.0 + PAGE_SIZE - 1) & !(PAGE_SIZE - 1))`
(VirtAddr::align_up).

An address within `PAGE_SIZE-1` (or `align-1`) of u64::MAX wraps the
round-up to 0/a low page -- the "aligned up" bound silently aliases
low memory. This is the same unchecked-arithmetic class the
R-INIT-REV-1-1 census healed in pmm.rs's BootInfo loops; the
address primitives never got the convention. Reach: boot-time
window clipping and any future caller aligning untrusted ends.
Heal: `checked_add` fail-closed or expect-gated on all three sites.

## Record surfaces

- Pin module: `kernel/tests/r01a-host/src/r_audit_mm.rs` (defect
  pins assert the HEALED shape -- red by design; defective-site +
  census + bookkeeping pins green).
- Evidence: `kernel/logs/w25-audit-mm/` (census.txt, sites.txt,
  suite.txt, fmt.txt, us-ascii.txt, markers.txt); sidecar
  `kernel/logs/solo-integration/w25-audit-mm.cmd.txt`.
- Ledger: `docs/tracku/AUDIT_FINDINGS.md` -- `### w25-audit-mm
  findings` section + five `| F-MM-n | ... | w25-audit-mm | OPEN |`
  rows (fix lane pending).
- Census re-aims in the pin: TRACK-U rows 1_288 (+1), `pub mod`
  decls 1_502 (+1), `fn defect_` sites 1_699 (+5 self), kernel/src
  dir_loc 176_005 (unchanged -- record-only), mm dir_loc 8_199.

## Corrective addendum (corr-w25-mm)

Closed by lane `corr-w25-mm` (branch `corr/w25-mm`, forked at
`wave1-integration` tip `6182be939`); heals landed byte-real in
`kernel/src/mm/` and the five armed `defect_mm*` pins flip GREEN
via real literals. The frozen findings text above stays verbatim;
this addendum is append-only.

| id | status | closure |
|----|--------|---------|
| F-MM-1 | CLOSED | `PhysFrame::from_number` (`kernel/src/mm/frame.rs`) computes the frame start via `n.checked_mul(PAGE_SIZE)` gated on the 52-bit physical space (`Some(v) if v <= 0x000F_FFFF_FFFF_FFFF`) and panics on refusal -- a huge frame number can no longer alias a low physical page. |
| F-MM-2 | CLOSED | `VirtAddr::to_phys` and `PhysAddr::to_virt` (`kernel/src/mm/address.rs`) reuse the file's own `checked_to_phys`/`checked_to_virt` and panic honestly on refusal -- the documented "Panics" contract is now real; no unchecked `DIRECT_MAP_OFFSET` arithmetic remains. |
| F-MM-3 | CLOSED | `send_tlb_shootdown_ipi_apic` and `send_tlb_shootdown_ipi` (non-topology arm, `kernel/src/mm/tlb.rs`) return `Result<(), TlbShootdownError>`; the `icr_wait_idle` timeout propagates `Err(UnsupportedCpu)` like the topology arm, and the TLB_INDEX_TO_APIC call site faults the request (`ShootdownState::Faulted` + `r01d_trace`) instead of proceeding to `WaitingForAcks`. |
| F-MM-4 | CLOSED | `unquarantine_tlb_cpu` (`kernel/src/mm/tlb.rs`) clears `QUARANTINED_TLB_CPUS` only under a re-check that `ONLINE_TLB_CPUS` still carries the bit after the flush, and re-arms the quarantine record + returns `false` when a `mark_tlb_cpu_offline` is observed mid-window -- the terminal-for-boot eviction contract stands. |
| F-MM-5 | CLOSED | `PhysAddr::align_up`/`align_up_to` and `VirtAddr::align_up` (`kernel/src/mm/address.rs`) add the round-up bias via `self.0.checked_add(...)` and panic honestly on refusal -- the wrap-to-0 class is closed (the R-INIT-REV-1-1 convention applied). |
