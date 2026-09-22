# r41-3 — Phase 41.3: the TCG SVM regression grid (T — the live column)

Head: `hoplite/parion-f1e092d0` at `dd29b520` (lane branch `p41/3-tcggrid`).
Sidecar: `kernel/logs/solo-integration/r41-3-tcggrid.cmd.txt`.
Runner: `tools/run-r38-2-tcg.sh --init-features {pt,ptvblk,ptgpu}
--intremap {0,1} --repeat 3 --timeout 300` (feature set
`r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm`;
QEMU 6.2.0 `-accel tcg -cpu qemu64,+svm,+npt -machine q35`; private
CARGO_TARGET_DIR per cell — the 34.3 last-writer-wins hazard).
Vmentry carriers: `tools/run-r30-{1,2,6}-tcg.sh` — survived the 39.4
removal verbatim; the honest carrier for each leg.

## (a) The mechanism grid — 6 cells, 18 runs, all green

Every cell: `iter1_marker_chains=present_in_order`,
`iter2_marker_chains=present_in_order`, `iter3_marker_chains=present_in_order`,
`exit_status=0` (QEMU exit 124 is the designed timeout exit).

| cell | vs `r38-2b` | vs `r39-4-tcg` | vs `r39-6-corr` | verdict |
|---|---|---|---|---|
| pt-ir0    | named-drift | named-drift | — (no such cell) | no regression |
| pt-ir1    | named-drift | named-drift | named-drift | no regression |
| ptvblk-ir0 | named-drift | named-drift | **byte-identical**¹ | no regression |
| ptvblk-ir1 | named-drift | named-drift | named-drift | no regression |
| ptgpu-ir0 | named-drift | named-drift | — (no such cell) | no regression |
| ptgpu-ir1 | named-drift | named-drift | named-drift | no regression |
| vmentry-r30-1 | n/a (runner leg) | n/a | n/a | PASS — refusal + door chain verbatim |
| vmentry-r30-2 | n/a (runner leg) | n/a | n/a | PASS — 23-marker chain |
| vmentry-r30-6 | n/a (runner leg) | n/a | n/a | PASS — 35-marker chain + §9 teardown |

¹ ptvblk-ir0 vs `r39-6-corr`: zero diffed marker lines on all 3
iterations after value normalization — the strongest parity cell.

Comparison method: marker-stream diff of the raw serial logs (all
`[vmm_smoke]`/`[VM]`/`[IOMMU]`/`[P37-*]`/`[DMA]`/`[TEARDOWN]`/`[loader]`
lines), with volatile values normalized — physical addresses
(`0x…`), counts, and the runner's `NNN:` serial-position prefixes — then
sorted-set and sequence diffs. The `iterN_*_verbatim` cmd.txt fields were
also diffed directly.

## Named drift classes (all residuals fall in already-named classes)

- **PA/HPA allocator layout** — `slpt=`/`ce@`/`table=`/`gpa`/`hpa`
  values differ run-to-run and differ between a baseline's own
  iterations. Not a mechanism change.
- **39.7 Navi33 relocation** (`2b3631bc`, merged after the r39-4
  baseline): the kernel-side `[IOMMU] program summary` line no longer
  prints the `gpu_blocked=` observability token (the Navi33 candidate
  policy moved out of Ring 0 to `tools/navi33_candidates.py`). The
  blocked-domain program itself is identical.
- **39.6 fault2 arc** (`a85bdbbe`, merged after the r39-4 baseline):
  ptvblk cells additionally emit the `pt fault2 …` marker family
  (map/attach refusals, `recorded reason=`, `refault`, `quiesce`,
  `re-detach`, `settle`) plus the matching `[P37-FAULT]` journal lines —
  additive markers, every pre-39.6 marker still present verbatim.
- **Serial-interleave splices** (the DQ-34-6(i)/38.8 residual class):
  e.g. `[loader] device claim failed reason=DEVICE_CLAIMED[vmm_smoke]
  vm_create OK backend=SVM`, or `mapped=[init-tx] frame retype failed`
  with `944 intervals=3` landing on the next line — the marker content
  is complete, glued mid-line by concurrent serial writes.
- **Settle-poll / cardinality nondeterminism** (the class r39-4's
  sidecar named verbatim): GETFAULT `recorded none` poll counts,
  `[SVM] NPT map range` ±1–2, `window frames=`/`mapped=`/`intervals=`
  values (944 vs 951, 3 vs 1 — live-heap fragmentation), transient
  retry diagnostics (`[SPAWN] door stack staging failed`, `[init-tx]
  tcb retype failed`, `[#GP DEBUG]`/`[DEBUG] Stack dump`,
  `SYS_PROCESS_EXIT: DmaDomain not quiesced`) — these are flake-class
  lines that appear or not run-to-run; their *absence* in r41-3 means
  the run exited cleaner, not that a mechanism marker was lost. A
  line-shape audit confirms no baseline marker kind is missing except
  the removed `gpu_blocked=` token.

## (b) The vmentry-gate family — 3 legs, all PASS

Carrier files (39.4-surviving, unmodified): `tools/run-r30-1-tcg.sh`
(18-marker chain), `tools/run-r30-2-tcg.sh` (23 markers — adds the
bulk-map window chain), `tools/run-r30-6-tcg.sh` (35 markers — adds the
door sweep + §9 never-entered teardown). Logs:
`vmentry-r30-1/r30-1-tcg.log`, `vmentry-r30-2/r30-2-tcg.log`,
`vmentry-r30-6/r30-6-tcg.log`.

Refusal evidence verbatim (identical on all three legs):

```
[SVM] CPUID 0x8000000A decoded: revision=0x1 asid_count=16 np=true nrips=false decode_assist=false
[SVM] feature nrips=false
[VM] SYS_VCPU_RUN: nrips
[VMM] VCPU_RUN refused: nrips
```

`SYS_VCPU_RUN` returns `SYS_ERR_VM_UNSUPPORTED`
(`VmmError::MissingCapability("nrips")`) — the `svm_vcpu_run` gate
(`kernel/src/vm.rs`): `np` then `nrips`, both *before* VMCB intercept
programming. The `SYS_VCPU_REGS` door chain then runs on the
created-but-refused vcpu (`vcpu_regs rax write+read-back 0xa1a1`, `rip
write+read-back 0x1000`, `nrip read`, `unallocated reg refused`, `nrip
write refused`, `unallocated op refused`, `vcpu paused`). Zero
occurrences of `guest exit matrix observed` on any leg.

Runner verdicts verbatim:

- r30-1: `[PASS] r30-1 TCG leg — SYS_VCPU_RUN refused
  MissingCapability("nrips") as pinned AND the SYS_VCPU_REGS door chain
  ran on the created-but-refused vcpu`
- r30-2: the 23-marker chain incl. `r30-2 window cnode minted (radix
  10)`, `gmem_map_range mapped=`, `overlap refused`, `unmap
  head+tail+interior ok`, the same typed refusal, the door chain — PASS.
- r30-6: the 35-marker chain incl. `vm_inject_interrupt accepted
  vector=0x40`, the door-chain sweep, `vcpu paused (never-entered)`,
  `re-unmap refused`, `window cnode revoked`, `[TEARDOWN] vCPU 1 freed
  ever_entered=false`, `Vm 1 freed run_cpu_mask=0x0`, `GuestMemory 1
  quarantined: SVM NPT flush (VMCB TLB_CONTROL) is host-gated in A4` —
  PASS.

## (c) The bound, verbatim

**DQ-29-1's answer stands** (`kernel/logs/r29-dq/NOTES.md`, quoted):

> TCG on this box advertises `svm`+`npt` to guests but **not**
> `nrip-save` on the pinned profile CPU (`qemu64,+svm,+npt`; also `max`).
> The kernel's standing ruling refuses SVM guests without NRIPS
> (`svm.rs` `MissingCapability("nrips")`, no byte-advance fallback).
> Ring-3 `vmrun` runtime evidence is class K (AMD nested-KVM box —
> provisioning is user-owned). TCG carries the **fail-closed refusal
> leg only** (P29-R5). No shadow-paging/instruction-decode fallback is
> scheduled (P29-R6).

TCG = emulated SVM-only; `nrip-save` absent → **the refusal IS the cell's verdict; no guest executes** — quoted, never probed-around. The
`[SVM] feature nrips=false` decode line above is the mechanism-level
read of the same bound.

**No VMX TCG leg exists** — no VMX TCG leg exists in the runner set and
none can: TCG cannot emulate VT-x (the vendor twin bound). There is no
`tools/run-*-vmx*-tcg*` runner and none can be armed; the matrix's VMX
column is carried by the static verifier (H) plus the KVM/HW parked
legs, never by TCG.
