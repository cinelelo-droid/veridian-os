# A-30-1: `SYS_VCPU_SREGS` — the VMM segment door (row 72, consumed)

- **Date:** 2026-09-28
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment. Row 72 leaves
  the typed reserved arm for a served door: the A-30-1
  named-not-consumed slot is consumed at DQ-31-3's first K-capable
  phase (nested KVM/VMX available — `feat/w2-vcpu-sregs-72`). One
  dispatch arm is adjoined; one reserved alternation is re-aimed; the
  sreg-id space is the closed-extensible append at `VCPU_REG_END` that
  the freeze already recorded ("`VCPU_REG_END`=19 covers the
  register-enum growth A-30-1 needs"). No existing row's wire shape
  changes.

## Context

`vmm_smoke`'s BOOT-SPEC §5 programs the protected-mode-entry guest
state — the Linux 32-bit boot protocol's entry profile — as
segment-block writes before first entry: per-segment
selector/base/limit/access-rights for ES, CS, SS, DS, FS, GS, LDTR,
TR, GDTR/IDTR base+limit, and CR0/CR3/CR4/EFER. Phase 30.1 named the
door (`SYS_VCPU_SREGS`) but parked the row behind DQ-31-3: the
speculation was that row 71's `SYS_VCPU_REGS` register door might
absorb the surface. The wave-2 K-capable phase made the trigger fire:
`kvm_intel nested=Y` + `/dev/kvm` + QEMU give the lane real
`vmlaunch` evidence, and the segment block is a distinct door — its
fields live in a different machine-domain (VMCS guest-state field
encodings / VMCB save area) than the GPR frame.

## The consumed wire shape

Same scalar register map as row 71 (P30-R4 / DQ-30-2 — scalars only,
no user pointer):

| Reg | In | Out |
|-----|----|-----|
| RAX | `SYS_VCPU_SREGS` (72) | `0` / typed refusal |
| RDI | vcpu CPtr (`Vcpu`+WRITE) | — |
| RSI | op — `VCPU_SREGS_OP_READ` (0) / `VCPU_SREGS_OP_WRITE` (1) | — |
| RDX | `sreg_id` (`VCPU_SREG_*`, 19–58) | field value on `READ` success |
| R10 | write value (`WRITE` only) | — |

Refusals (identical classes to row 71): unallocated op or sreg-id →
`SYS_ERR_VM_INVALID` (`InvalidArgument`); a dying or non-`Parked` vCPU
→ `SYS_ERR_VM_INVALID` (`VcpuDying` / `VcpuNotParked`); missing
WRITE/valid-CDT/dead-cap shapes → the usual `SYS_ERR_VM_DENIED` /
`SYS_ERR_VM_INVALID` band. The §9.5 currency records
(`last_cpu`/`cpu_history`) are untouched — the door is not an entry.

## The sreg-id space — closed-extensible append at `VCPU_REG_END`

Ids `19`–`58`, dense, in per-segment blocks in ES..TR order —
selector, base, limit, access-rights — then GDTR/IDTR base+limit,
then CR0/CR3/CR4/EFER; `VCPU_SREG_END`=59 closes the block. Ids below
19 name row-71 registers — `InvalidArgument` at this door, not an
alias (and conversely, the row-71 door refuses ids ≥ `VCPU_REG_END`).
`*_AR` values carry the VMCS access-rights word (32-bit; bit16 =
unusable — LDTR's legal posture); the SVM backend translates to/from
the 16-bit VMCB `attrib` packing (`(ar & 0xff) | ((ar >> 4) & 0xf00)`)
and drops bit16 — the unusable marker has no VMCB twin.

## Backend behavior

- **VMX** — the door programs a staged `VcpuSregImage` carried on the
  `Vmcs`. The run arm writes the whole image into the loaded VMCS at
  first entry (the authored program IS the guest-state configure —
  CR0/CR4 clamp through the `IA32_VMX_CR*_FIXED0/1` windows, so an
  authored value keeps only the bits the CPU can enter with;
  unrestricted-guest waives the fixed-1 PE/PG requirement) and only
  the door-dirty set on resume entries — guest-evolved state is never
  clobbered. Post-exit the arm syncs all 40 fields back into the
  image, so a `Parked` read observes the effective entered state. A
  pre-first-entry read returns exactly what the first `vmlaunch`
  carries (the image is seeded with the real-mode create profile —
  the previous literal set, unchanged).
- **SVM** — the door reads/writes the VMCB save area directly; the
  VMCB IS the hardware-updated state, so no image or apply step is
  needed.
- **ModelOnly** — the honest host-test image
  (`VcpuBackendState::ModelOnly { regs, sregs }`): door writes land on
  the stored fields; reads return them verbatim. The r01a-host pins
  exercise the real `CapabilitySpace::vcpu_sregs` path end-to-end.

## Evidence (lane `w2-vcpu-sregs-72`)

`vmm_smoke` authors `DS.base=0x4000` plus GDTR/IDTR/SS/CR3 legs before
first entry; the payload's `mov ax,[0x2000]` then faults at GPA
`0x6000` instead of the flat map's `0x2000` — the guest-observable
proof that the door-authored block reached the real VMCS
(KVM-Intel). Door read/write round-trips, the
`[HYP] vmcs guest sregs: N door fields applied` apply markers, and the
synced post-exit reads are pinned in
`kernel/logs/kvm-sregs-72/<leg>/logs/w2-sregs-kvm.log` and
`docs/tracku/W2_VCPU_SREGS_72.md`.

## Surface touched

`shared/src/syscall_abi.rs` — `[consts shared/src/syscall_abi.rs]`:

`SYS_VCPU_SREGS` `72` adjoined beside the kept
`SYS_DEVICE_RESERVED_72` alias; `VCPU_SREGS_OP_READ` `0`;
`VCPU_SREGS_OP_WRITE` `1`; the sreg-id block
`VCPU_SREG_ES_SEL`/`VCPU_SREG_CS_SEL`/`VCPU_SREG_SS_SEL`/
`VCPU_SREG_DS_SEL`/`VCPU_SREG_FS_SEL`/`VCPU_SREG_GS_SEL`/
`VCPU_SREG_LDTR_SEL`/`VCPU_SREG_TR_SEL`,
`VCPU_SREG_ES_BASE`/`VCPU_SREG_CS_BASE`/`VCPU_SREG_SS_BASE`/
`VCPU_SREG_DS_BASE`/`VCPU_SREG_FS_BASE`/`VCPU_SREG_GS_BASE`/
`VCPU_SREG_LDTR_BASE`/`VCPU_SREG_TR_BASE`,
`VCPU_SREG_ES_LIMIT`/`VCPU_SREG_CS_LIMIT`/`VCPU_SREG_SS_LIMIT`/
`VCPU_SREG_DS_LIMIT`/`VCPU_SREG_FS_LIMIT`/`VCPU_SREG_GS_LIMIT`/
`VCPU_SREG_LDTR_LIMIT`/`VCPU_SREG_TR_LIMIT`,
`VCPU_SREG_ES_AR`/`VCPU_SREG_CS_AR`/`VCPU_SREG_SS_AR`/
`VCPU_SREG_DS_AR`/`VCPU_SREG_FS_AR`/`VCPU_SREG_GS_AR`/
`VCPU_SREG_LDTR_AR`/`VCPU_SREG_TR_AR`,
`VCPU_SREG_GDTR_BASE`/`VCPU_SREG_GDTR_LIMIT`/
`VCPU_SREG_IDTR_BASE`/`VCPU_SREG_IDTR_LIMIT`,
`VCPU_SREG_CR0`/`VCPU_SREG_CR3`/`VCPU_SREG_CR4`/`VCPU_SREG_EFER`,
`VCPU_SREG_END` `59`; the `//!` register-map row adjoined.

`kernel/src/syscall/abi.rs` — `[consts kernel/src/syscall/abi.rs]`:
the identical twin block (twin parity is `abi_gates`-asserted).

`kernel/src/syscall/mod.rs` — `[dispatch kernel/src/syscall/mod.rs]`:

- `arm SYS_VCPU_SREGS` + `body SYS_VCPU_SREGS` adjoined.
- The reserved alternation re-aimed: `arm SYS_DEVICE_RESERVED_72 |
  SYS_DEVICE_RESERVED_78 | SYS_DEVICE_RESERVED_79` → `arm
  SYS_DEVICE_RESERVED_78 | SYS_DEVICE_RESERVED_79` (and its `body`
  row; the refusal body is byte-identical — membership drift only).
- `arms = 78`, `members = 82`.

The freeze doc `ABI-FREEZE-1.0.md` — the doc-hash rows for this
amendment: §2 (implemented 74→75, reserved 6→5, named-not-consumed
2→1, const twin 86→87, members 80→82), §12 (member count 77→78);
plus the §3 row 72 adjoined and the §4 reserved-table row 72
removed — both named above — and §13 this record.

`docs/ring0/decisions/` — this file adjoined.

Call/implementation sites (no decl rows — non-watched):
`kernel/src/cap/space.rs` `vcpu_sregs` (cap-gate twin of
`vcpu_regs`); `kernel/src/vm.rs` `VcpuSreg`/`VcpuSregImage` +
`VcpuObject::sregs`/`sreg_read`/`sreg_write`;
`kernel/src/arch/x86_64/vmx.rs` `Vmcs.sregs`, `SREG_VMCS_FIELDS`,
`sreg_effective`, `sregs_real_mode_seed`, `apply_sregs_to_vmcs`,
`sync_sregs_from_vmcs`, and `configure_vmcs_guest_state(&mut sregs)`;
`kernel/src/arch/x86_64/vmxrun.rs` apply/sync wiring;
`kernel/src/arch/x86_64/svm.rs` `VmcbPage::sreg_read`/`sreg_write` +
`ar_to_attrib`/`attrib_to_ar`; `libveridian/src/syscalls.rs`
`vcpu_sregs`/`vcpu_sreg_read`/`vcpu_sreg_write`;
`vmm_smoke/src/main.rs` door legs; `tools/run-w2-sregs-kvm.sh`.

## Consequences

- Row 72 is served: `SYS_VCPU_SREGS` accepts the row-71 scalar map's
  arguments and returns `0` + RDX on `READ`; every other reserved row
  keeps its verbatim refusal (the re-aimed alternation still returns
  `SYS_ERR_DMA_UNSUPPORTED`).
- `SYS_DEVICE_RESERVED_72` stays declared at `72` — a dual-name
  alias, same convention as the remaining reserved rows.
- The sreg-id space is closed: growth rides a future amendment at
  `VCPU_SREG_END`, never a renumbering of the row-71 space.
- Every other row's wire shape is unchanged; the §13 record row and
  the regenerated manifest carry this amendment.
