# A-29-1 — DRAFT amendment text: `SYS_VCPU_REGS` (proposed row 71)

**Status: DRAFT for architect filing — NOT normative.** This text lives
in the 29.4 lane doc only; `docs/ring0/` normative tables are untouched
(contract-frozen). Row 71 is the architect-allocated number per DQ-29-4
(R0_E1 next-free row).

> **Status update (Phase 30.1): consumed/ratified.** The register door
> half of this draft landed on row 71 per the architect's DQ
> dispositions (DQ-30-2 = this draft's scalar encoding; DQ-30-1(b) moved
> `set_guest_boot_real_mode` — with the 29.7 `EFER.SVME` arming — to
> `SYS_VCPU_CREATE`/`provision_vcpu_state`, so door writes before the
> first entry stick). Allocation recorded here; the normative
> `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` table append is flagged for
> the architect's 30.6 doc pass. **Residual:** the draft's second half —
> `SYS_VCPU_RUN` exit-payload repacking (`R8` := NRIP for RIP-advance) —
> is NOT landed by 30.1; it remains draft text pending its own row.

## Motivation (DQ-29-4)

`SYS_VCPU_RUN` (row 52) returns `RAX=0, RDX=exit_kind, R8=payload0,
R9=payload1` on a guest exit. That wire cannot:

- return CPUID `EAX:EBX:ECX:EDX`, `IN` data, or `RDMSR` `EDX:EAX`
  results to the guest,
- advance guest `RIP` past the exiting instruction (the payload program
  would re-execute the same instruction on resume),
- write any guest GPR at all — the VMM is read-only w.r.t. the register
  file.

Without a register door the K-leg exit matrix in this phase produces
`VmExit` records the VMM can only observe, not answer. Row 71 closes
that gap.

## Proposed row text (R0_E1 table row 71)

| # | Name | RDI | RSI | RDX | R10 | R8 | R9 | RAX out |
|---|------|-----|-----|-----|-----|----|----|---------|
| 71 | `SYS_VCPU_REGS` | vcpu_cptr | op | reg_id | value / out_ptr | — | — | 0 / err |

- `op` (`RSI`): `0` = read register, `1` = write register,
  `2` = set `RIP` (advance), `3` = read `NRIP` (the
  hardware-provided next-RIP the `VMCB` carries under NRIP-save).
- `reg_id` (`RDX`): a closed enumeration over the architecturally
  writable GPR set + `RIP`/`RFLAGS`; SVM guest state per
  `SvmExitFrame` + `VMCB` save fields. Unallocated ids →
  `SYS_ERR_VM_INVALID`.
- `value`/`out_ptr` (`R10`): write value for op 1/2; a userspace
  pointer the kernel writes through for op 0/3 (same copyout
  convention as `SYS_VCPU_RUN`'s out-registers, i.e. value returned in
  `RDX` on success instead — see "encoding choice" below).

### Encoding choice (recommended)

Keep the door register-file shaped and avoid a user pointer entirely:
`op=0/3` return the register value in `RDX` alongside `RAX=0`; `op=1/2`
take the value in `R10`. This matches the existing VM op convention
(scalars in, scalars out; no kernel→user copyout door other than the
fixed out-registers).

## `SYS_VCPU_RUN` exit payload packing (DQ-29-4, amendment half)

On `SYS_VCPU_RUN` success the wire becomes:

- `RAX = 0`, `RDX = exit_kind` (unchanged `VmExit` taxonomy).
- `R8 = guest NRIP` (VMCB `next_rip`) for `Io`, `Msr`, `Cpuid`, `Halt`
  exits — the VMM advances `RIP := NRIP` via `SYS_VCPU_REGS` op 2
  before resuming, which is exactly what NRIP-save exists for.
- `R9 = exit-specific payload` (port/MSR index/leaf/fault GPA —
  carries over the current payload1).
- For exits without a meaningful NRIP (`Npf`, `Exception`,
  `ExternalInterrupt`, `Shutdown`, `Unknown`) `R8` = current `RIP`
  instead — still well-defined, still resumable.

## Draft consequence notes (non-normative)

- The run arm already persists the full guest GPR frame
  (`SvmExitFrame` on `VcpuBackendState::Svm`) plus VMCB `RIP`/`NRIP`,
  so row 71 is a read/write door over state the kernel already holds —
  no new kernel state.
- `MissingCapability("nrips")` (P29-R5) stays the refusal that proves
  the `R8` packing is trustworthy: under NRIP-save, VMCB NRIP is always
  architecturally valid, never emulated.
- Until row 71 lands, `vmm_smoke` runs refusal-only and the K-leg exit
  matrix is observable but not answerable — exactly the honest evidence
  split P29-R8 requires.
