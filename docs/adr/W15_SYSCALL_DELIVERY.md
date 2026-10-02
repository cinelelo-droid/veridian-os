# ADR W15 -- Guest syscall delivery: kernel-owned MSR save/restore

Lane: `w15-syscall-delivery` (impl) -- branch `feat/w15-syscall-delivery`,
PR base `wave1/integration`. Evidence: the fresh canonical carrier log
`kernel/logs/w15-syscall-delivery/carrier-release.host-smp1-m768.log`
(sha256 `87df45e2493dd13f104d553cd6bc79b6ab57df726b4a135e5021cdbe3c9d5156`,
182,445 lines) and host pin file
`kernel/tests/r01a-host/src/r_w15_syscall_delivery.rs`.

## Context

The W15 frontier past userspace requires the guest's `syscall` instruction
to vector to its own kernel entry: `EFER.SCE` enables the opcode and
`STAR`/`LSTAR`/`CSTAR`/`SFMASK` carry the segment/entry/flag state --
`KERNEL_GS_BASE` rides the same set (`swapgs` at the entry point). Before
this lane, every guest `wrmsr` to those indexes exited unconditionally and
hit the `msr_write_kind` `Unsupported` arm in `vmm_smoke`'s boot consumer --
swallowed (`unsupported_msrs=3` on the prior frontier), so no authored
values ever reached hardware. The PHYSICAL LSTAR stayed at the host's own
`syscall_entry` (programmed per-core in `syscall::init_core`), so any
userspace `syscall` would have dispatched the host's handler in guest
context -- a confused host entry, not a null-target one. The swap's real
isolation value is stronger than a dispatch-to-zero: it keeps the host's
and the guest's LSTAR programs from crossing.

## Owner decision (ruling, verbatim)

"Guest syscall MSRs (STAR/LSTAR/SFMASK, EFER.SCE) are KERNEL-OWNED --
saved/restored by hardware on each VM exit/entry (the standard KVM
approach). No new VCPU_SREG_* rows; MSR exits stop reaching vmm_smoke
(document the observable door change in ADR/sidecar)."

## Mechanism (what landed)

All in `kernel/src/arch/x86_64/` -- in scope for this lane only because the
owner ruled the mechanism kernel-owned:

- `vmx.rs`: `Vmcs` gains `msr_bitmap` (one zeroed page refilled to
  all-ones, then `w15_msr_bitmap_pass` clears the read+write bits for the
  8 indexes of `W15_SWAP_MSRS` -- SYSENTER_CS/ESP/EIP, STAR, LSTAR, CSTAR,
  SFMASK, KERNEL_GS_BASE) and `msr_area` (one page holding two images:
  the guest image at offset 0, shared by the exit-store and entry-load
  lists, and the host image at `W15_HOST_MSR_IMAGE_OFF = 0x800` consumed
  by exit-load). `VMCS_CTRL_MSR_BITMAP` (field 0x2004) receives the
  bitmap page's physical address; `CPU_BASED_MSR_BITMAP_CTL` (bit 28)
  joins the proc-based desired fold. `configure_vmcs_msr_swap(&Vmcs)` authors the index fields
  of BOTH images, re-reads the host values live each arm, and vmwrites
  the bitmap address, the three area addresses, and the three counts.
- `vmxrun.rs`: the call sits inside `VMX_RUN_GATE` immediately after
  `configure_vmcs_execution_controls(caps, ept)` -- a separate call
  because that function's signature is pinned. First entry prints the
  arm marker `[HYP] VMCS msr swap ok: n=8 armed`.
- EFER stays exactly where it was: door-managed
  (`VCPU_SREG_EFER` -> `VMCS_GUEST_EFER`, LMA re-derived). Verify-only in
  this lane -- the leg records the SCE arm moment (`w15 efer sce armed`).

### The nested KVM constraint discovered and fixed

On the first armed run, `vmlaunch` failed with exit reason `0x80000022`
(bit 31 + reason 34, "VM-entry failure due to MSR loading"), qual `0x1`.
Under L0 KVM the vmcs12 entry-load list is read by
`nested_vmx_load_msr`, which returns `i+1` on failure -- entry 0 was
refused because the guest image was a zeroed page: every entry's index
field read as 0 (`MSR_IA32_P5_MC_ADDR`), which `kvm_emulate_msr_write`
rejects. Fix: author the index fields of the guest image too; the data
qwords stay untouched (zeros pre-first-entry, exit-store output after).

## Observable door change (the recorded consequence)

rdmsr/wrmsr of the 8 indexes now execute in-guest; those `VmExit::Msr`
exits stop reaching vmm_smoke entirely. Verified on the fresh log: zero
`w8 msr r/w` lines for 0x174/0x175/0x176/0xc0000081..0xc0000084/0xc0000102
while the door-managed indexes still exit (`w8 msr w0xc0000080` EFER,
`w8 msr w0xc0000100/101` FS/GS base), and `unsupported_msrs=0` on the
run-done census (was 3). `MsrWrite::Unsupported` becomes the fallback
disposition on a platform whose capability fold drops the bitmap bit --
the arm's semantics are unchanged, only its reachability changed; its doc
comment records the pass-through reality.

## Ring census (the evidence channel)

The run door's payload carries no RIP, so each counted exit pays one
`VCPU_REG_RIP` door read. A low-half->high-half (`>= 0xffff_8000_0000_0000`)
transition scores a user->kernel entry; the reverse a return whose recorded
site is the first user RIP after the kernel span -- the kernel->user
landing evidence (any return instruction class, not a SYSRET-specific
claim; no SYSRET emulation exists in the leg). The leg's own committed
`vm_inject_interrupt` calls debit the next landing (`w15_inj_in_flight`)
so injection landings never masquerade as guest-initiated calls. Counting
begins only after a high-half RIP has been seen -- pre-long-mode boot
churn stays out of the tables. The site tables cap at 8 distinct sites;
a ninth+ distinct site counts under `site_ovf` instead of dropping
silent. Closes with
`w15 sys done: entries= returns= injected= efer_sce= esites= rsites= site_ovf=`.

## Outcome on the fresh carrier run

`[HYP] VMCS msr swap ok: n=8 armed` -- mechanism live from first entry.
`w15 efer sce armed exits=22` -- SCE armed through the existing door.
Census: `entries=1 returns=0 injected=0 efer_sce=1 esites=1 rsites=0` --
the one kernel-side landing (rip 0xffffffff812a051a at exits=19) is the
early long-mode text transition, not a userspace dispatch.

Parked verbatim (the NEXT bound, per the work order's park rule): the
guest booted through initcalls to `Serial: 8250/16550 driver` (16,307
guest bytes) then dead-parked -- `w9 halt: rip=0xffffffff822b56cf if=1`
with `pit2 ch0_armed=0 lvtt=0` (no tick source the model generates);
one wake `vec=0x20` committed but its injected entry bounced once on
reason `0x80000021` (invalid guest state, interruptibility=blocked-by-STI
image) and the retry entered to a re-halt; 2048 polls without a further
deliverable vector. Userspace never ran, so no userspace `syscall` was
reachable this run -- the MSR path is armed and proven (zero exits, real
guest progress), the dispatch itself is parked on interrupt depth.
