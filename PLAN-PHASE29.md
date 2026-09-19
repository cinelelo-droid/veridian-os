# PLAN-PHASE29 — R0.5 runtime: a real `vmrun` from Ring 3 (Track B reopened, Ring-3 only)

**Base:** Phase-28 closure commit (refreshed at entry — P29-R1).
**Track:** B (hypervisor) reopened for the *Ring-3 path only*; R0.3
stabilisation. Second phase of `PLAN-ROADMAP-PHASES-28-42.md`.

**Why now:** Phases 30–38 all run Linux under a Ring-3 VMM. Today
`SYS_VCPU_RUN` has never executed a guest instruction from Ring 3: the
SVM arm of `VcpuObject::run` (`kernel/src/vm.rs`) returns
`UnsupportedBackendFeature("SVM vmrun is host-gated in A3")` and the only
real `vmrun` in the tree is the Phase-7-era in-kernel smoke
(`svm.rs::svm_vmrun_stub` behind `hypervisor-smoke`/`hypervisor-linux-smoke`).
Phase 29 turns the syscall arm into the real thing and produces the exit
evidence *before* any VMM is built on top of it.

**Evidence posture (settled by 28.4):** TCG on QEMU 6.2 and 9.2 exposes
`svm`+`npt` but **not nRIP-save**, and the kernel refuses SVM guests
without NRIPS by standing ruling (`svm.rs`: "no TCG byte-advance fallback").
Therefore **every runtime step below is class K** (nested KVM on the AMD
box via the `tools/run-qemu-linux-kvm.sh` profile). TCG contributes only
the refusal path (a `vmm_smoke` run under TCG must fail *closed* with the
named capability error) and H the model/unit tests. No shadow paging, no
instruction-length decoder, no TCG-only fallback is authorised to widen
T coverage (P28 DQ-28-4).

**Produces:** `vmm_smoke` grown into a bare-payload runner: a 4 KiB
16-bit real-mode guest blob loaded via `GMEM_MAP`, executed with
`VCPU_RUN`, each exit class observed with the ratified `RDX/R8/R9`
encoding, pause/resume, teardown; K logs archived under
`kernel/logs/r29-*`; R0_5 §7.5 "host-gated" rows for SVM rewritten to
"K-verified" (VMX rows stay HW/K-Intel gated → Phase 41).

Rulings are marked **PROPOSED** — planning lane; the architect ratifies.

## Normative inputs (binding)

- `docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md` — §2 object model, §7.5
  host-gated rows, §9 teardown ordering law, §9.5/A-13-2 currency records
  (`last_cpu`/`ever_entered`/run-CPU mask only on a *successful* entry).
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` rows 50–59; row 52
  `SYS_VCPU_RUN` → `RDX=exit kind, R8=payload0, R9=payload1`
  (`VCPU_RUN_EXIT_*`). No new rows without an amendment.
- `docs/ring0/R0_8_DRIVER_DOMAINS.md` §7.1 (VMM loop: `VCPU_RUN` blocks the
  runner thread; no async channel; no exit deadline).
- `docs/ring0/HYPERVISOR_STATE.md` — current state; updated in 29.6 only.
- `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` §3 — the kernel
  gains no device model, decoder, or boot protocol.
- `shared/src/slot_layout.rs` — additive-only (any new `vmm_smoke` slot is
  a new constant in its band, never a reuse).

## Rulings

| ID | Ruling (PROPOSED) |
|---|---|
| P29-R1 | Enter only on a Phase-28 closure base; P27-R1..R3 and P28-R3 carry (contracts normative, no hardware claims, no new native device code). |
| P29-R2 | **One `vmrun` implementation.** The Ring-3 arm reuses `svm_vmrun_stub` + the existing VMCB/hsave/NPT plumbing; no second entry/exit path is written. The in-kernel smoke paths (`hypervisor-smoke`, `hypervisor-linux-smoke`, `guest-control`) are not extended and remain frozen for removal in Phase 39. |
| P29-R3 | **NRIPS is a hard precondition** of the SVM arm of `VcpuObject::run`: `svm_nrips == false` → `VmmError::UnsupportedBackendFeature("nrips")` before any state is touched, and the currency records stay untouched (§9.5). No byte-advance or decode fallback, ever. |
| P29-R4 | **Exit translation is total and closed.** Every SVM `EXITCODE` maps to exactly one `VmExit` variant already in `kernel/src/vm.rs` (`Halt`, `Cpuid`, `Io`, `Msr`, `Npf`, `ExternalInterrupt`, `Shutdown`, `Exception`, `InvalidInstruction`, `Pause`, `Unknown`, …). Unmapped codes → `Unknown{code}`, never a panic and never a silent resume. The mapping table lives in one function with a unit test enumerating it (H). |
| P29-R5 | **RIP advance is the VMM's job for `Io`/`Msr`/`Cpuid`** using the NRIP the kernel returns in a payload word; the kernel never advances guest RIP on the VMM's behalf. On `Halt` the kernel sets nothing either — the VMM decides whether to resume past the `HLT`. |
| P29-R6 | The guest blob is data, not a driver: a hand-assembled `[u8; 4096]` checked into `vmm_smoke/payload/` with its assembly listing beside it; no assembler dependency is added to the build. |
| P29-R7 | Evidence classes are stated per step; a K result is never written as T or HW. The TCG run is a **PASS-by-refusal** test (the named capability error), not a runtime result. |

## Steps

| Step | Description | Doability | Depends on |
|---|---|---|---|
| 29.1 | **Refusal path first.** SVM arm of `VcpuObject::run`: NRIPS/NP precondition check (P29-R3) with the typed error; `vmm_smoke` under TCG (QEMU 9.2, `-cpu max,+svm,+npt`) prints `[VMM] VCPU_RUN refused: nrips` and exits 0 — pinned marker. H unit test on the precondition. | T (refusal) + H | — |
| 29.2 | **Real entry.** Wire the arm to `svm_vmrun_stub` with the vcpu's VMCB/hsave; NPT root from the `GuestMemory` object (already built by `GMEM_MAP`); intercepts programmed from the staged sets (`staged_io_intercepts`, MSR intercepts, `set_hlt_intercept`) at entry; §9.5 currency records written only after a successful `vmrun` return. Exit translation function + enumeration test (P29-R4). Payload words: `R8` = NRIP (next RIP) for `Io`/`Msr`/`Cpuid`/`Halt`; `R9` = exit-specific (port\|size\|dir for `Io`, MSR index for `Msr`, fault GPA for `Npf`, vector for `ExternalInterrupt`). Exact packing recorded in R0_E1 row 52's existing `VCPU_RUN_EXIT_*` note — additive text only. | K + H | 29.1 |
| 29.3 | **Bare payload + loader.** `vmm_smoke` maps 2 frames at GPA 0 and GPA 0x1000 (`GMEM_MAP`), copies the 4 KiB blob (16-bit: `CPUID` → `OUT 0xE9` → `RDMSR/WRMSR` on an intercepted MSR → load from GPA 0x2000 (unmapped → `Npf`) → `HLT`) and runs; the exit-class matrix `Cpuid`, `Io`, `Msr`, `Npf`, `Halt` is printed as `[VMM] exit=<kind> rip=<nrip> p1=<..>` lines, one per exit, then `[VMM] payload complete`. Requires **A-29-1** (29.2b) — rows 50–59 are fully allocated and none writes guest registers, so the VMM cannot advance RIP or return `CPUID`/`IN` results today. | K | 29.2, 29.2b |
| 29.2b | **A-29-1 — guest register door.** New Provisional row (first free row in the 60+ Vm/DMA neighbourhood is taken; proposed **row 71 `SYS_VCPU_REGS`** — see the cross-phase 71–79 allocation table in `PLAN-PHASE32.md`; architect assigns): `SYS_VCPU_SET_REGS` — RDI=vcpu_cptr, RSI=user ptr to a fixed `VcpuRegs` struct (RIP, RAX, RBX, RCX, RDX, RFLAGS; all-or-nothing, validated while the vcpu is *not* run-latched; Vcpu+WRITE). A companion `SYS_VCPU_GET_REGS` uses the same struct. Both are additive `shared/` constants + an R0_E1 row; no existing row changes. | K + H | 29.2 |
| 29.4 | **Host-tick pin.** A guest spin loop (no `HLT`) must return `ExternalInterrupt` on the host scheduler tick within one tick period; `vmm_smoke` counts N such exits then pauses (`VCPU_PAUSE`) and resumes; marker `[VMM] tick exits=<n>`. This is the only preemption path until Phase 36. | K | 29.3 |
| 29.5 | **Teardown live.** After `Halt`: `VCPU_PAUSE` → object destruction in the §9 order → `GMEM_UNMAP` → frames freed; quarantine-keeps-object semantics verified live (a `run` on a quarantined vcpu returns the typed error, never enters). Sidecar records the ordering. | K | 29.3 |
| 29.6 | **Evidence + docs.** K runs on the AMD box via a `tools/run-qemu-linux-kvm.sh`-style profile for the Ring-3 path (`--vmm-smoke`), logs under `kernel/logs/r29-k/`; `HYPERVISOR_STATE.md` and R0_5 §7.5 SVM rows updated to "K-verified (Phase 29)" — status text only; VMX rows unchanged. | K + doc | 29.3–29.5 |
| 29-rev | Fidelity review: exit table vs APM Vol. 2 EXITCODE list; §9.5 currency law under refusal and under real exits; no in-kernel smoke path touched (P29-R2). | review | all |

Lane discipline as Phases 27/28: one commit per step, sidecar per step
under `kernel/logs/solo-integration/r29-*-*.cmd.txt`. Ownership: 29.1/29.2
`kernel/src/vm.rs` + minimal `svm.rs` visibility changes; 29.2b `shared/`
(additive syscall constants) + `vm.rs`; 29.3–29.5 `vmm_smoke/`; 29.6 docs +
`tools/`. No `crates/` or IOMMU code.

## Carries — open deferrals + findings dispositioned

| Item | Source | Disposition here |
|---|---|---|
| R0_5 §7.5 host-gated SVM rows | P11.5/P14 | closed by 29.2/29.6 on K |
| R0_5 §7.5 host-gated VMX rows | P14 | unchanged → Phase 41 (Intel matrix) |
| Forced-exit doorbell / exit deadline | R0_8 §7.1 item 4 | stays deferred → Phase 36 `SYS_VCPU_KICK` |
| G-19-2b NPT shootdown | P19 | not needed for a single-vcpu single-mapping payload; → Phase 37 |
| In-kernel smoke device models (PIT/ACPI-PM/UART/APIC in `svm.rs`) | P7 | frozen (ARCH-DECISION-3 §3); not reused by the Ring-3 arm |
| `linux-guest-embedded-payload` feature | P7 | frozen; Linux boot is Phase 30 via the Ring-3 VMM |

## Design questions (provisional)

- **DQ-29-2 Register door shape (A-29-1).** Struct-by-pointer (one
  syscall, fixed 6-register struct) vs one register per call. Default:
  struct — one copy-in under the usercopy recovery window, atomic w.r.t.
  the run latch. Never overload `VM_INJECT_INTERRUPT` or the intercept
  setters for this.
- **DQ-29-3 Where the NPT root comes from.** The `GuestMemory` object
  already owns second-level tables for `GMEM_MAP`; 29.2 uses that root
  directly. If the current tables are EPT-shaped only, the SVM NPT
  builder is a 29.2 sub-step, not a new object.
- **DQ-29-4 Host-tick vs `Timer` exit.** `VmExit::Timer` exists; the host
  scheduler tick arriving during guest execution is an
  `ExternalInterrupt` (physical vector), not `Timer`. Default: 29.4 pins
  `ExternalInterrupt`; `Timer` stays reserved for a guest-visible timer
  intercept (Phase 36).

## Out of scope

Linux boot; any device model; guest interrupts other than the host tick;
VMX runtime; multi-vcpu; SMP shootdown of NPT; TCG runtime (refused by
ruling); MSI/MSI-X; any change to the in-kernel smoke features other than
leaving them compiling.

## Ledger

| Step | Description | Status | Commit |
|---|---|---|---|
| — | (plan draft — no implementation rows) | — | — |

## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase29: PLAN-PHASE29 draft` |
| ARCHITECT (rulings + step acceptance) | — |
| RE-REVIEWER | — |
