# Ring 0 roadmap
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Organizar a evolução para Kernel 1.0 por tracks paralelos e gates de convergência.

## Estado e âmbito

**Scaffold de roadmap.** Não autoriza implementação. Cada fase exige evidência e preservação de boundaries em RING0_CHARTER.md.

| Fase | Objetivo e artefactos | Blockers / saída | Proibido antes da saída |
| --- | --- | --- | --- |
| R0.0 | Baseline e 12 documentos | Inventário/invariantes auditados | Implementação R0.x |
| R0.1 | Contrato e threat model | IDs, owners e revisão | Congelar ABI |
| R0.2 | Plataforma x86-64 genérica | MADT/topologia/timers | Prometer hardware global |
| R0.3 | Estabilizar AMD SVM/NPT | run atual, init ou limite explícito | Declarar maturidade sem evidência |
| R0.4 | Paridade Intel VMX/EPT | hardware Intel evidence | Claims de paridade |
| R0.5 | Interface virtualização comum | VM/vCPU/memory ABI | VMM Ring 3 amplo |
| R0.6 | AMD-Vi | design ratified-amended em `docs/ring0/R0_6_IOMMU_DESIGN.md`; Phase 18 implementou as superfícies de software do contrato (`CapType::DmaDomain` 17, syscalls 60–66, map/unmap, quiesce+teardown, fault surface, attach/detach fail-closed). Programação de DTE/contexto, IOTLB per-domain, interrupt remapping, faltas reais e evidência AMD-Vi/VT-d continuam host-gated. | Passthrough |
| R0.7 | Intel VT-d | mesmos gates + hardware | Passthrough |
| R0.8 | Driver domains/VMM Ring 3 | ownership e ABI | Device models kernel |
| R0.9 | Caps/IPC/MM audit | invariantes/testes | ABI freeze |
| R0.10 | SMP/concurrency hardening | stress/ack/lifecycle | Escalar CPU support |
| R0.11 | Security hardening | threat tests/fuzz plan | Tier 1 claims |
| R0.12 | ABI freeze | compat policy/review | Mudanças wire ad hoc |
| R0.13 | Matriz multiplataforma | Intel/AMD regressions | Kernel 1.0 |
| R0.14 | Kernel 1.0 | todos os gates | crescimento do TCB |

## Tracks paralelos

- Track A: Platform.
- Track B: Virtualization.
- Track C: Capabilities/IPC/SMP invariants.
- Track D: IOMMU/device ownership.
- Track E: Ring 3 ABI/services.
- Track F: Validation.

Convergências: C+E antes de ABI freeze; A+D antes de passthrough; B+E antes de VMM Ring 3; todos antes de R0.14.

## Próxima fase recomendada

Posição atual (Phase 17 concluído, 2026-09-09): R0.5 está
**RATIFIED-AMENDED** (§7.4) e a implementação **CONFORMANT — AS FIXED**
(§7.5).  A Track B (virtualização) fica em espera de **evidência em
hardware** — `vmlaunch`/`vmrun` reais, INVEPT/flush ASID, `vmclear`
cross-CPU e teardown multi-AP são host-gated.

A **Track D — Phase 16 (R0.6 design) está RATIFIED-AMENDED** (veredicto do
arquiteto 2026-09-09): `docs/ring0/R0_6_IOMMU_DESIGN.md` contém as
resoluções ratificadas das cinco perguntas de design (DQ-1..5), as
decisões A16-D-1..13, a cláusula do veredicto A-16-5 (eligibilidade de
teardown de domínio `Quarantined`), e a disposição dos gaps F-15-x.

A **Track A — Phase 17 (R0.6 Track-A prerequisites) está COMPLETE**
(commits 4c4527a → 17.2/17.3): a identidade BDF estável, o avaliador
`IommuAssignmentPolicy` puro, e o gate `DeviceBroker::may_be_assigned`
foram implementados e verificados em host. Ver `PLAN-PHASE17.md` e os
sidecars em `kernel/logs/solo-integration/17.*-*.cmd.txt`.

A **Phase 18 (R0.6 implementation surface) está CLOSED**
(commits `58e3adb1`→`2e4460fa`): a fase implementou o contrato
ratificado-amendado em software — `DmaDomain` cap/syscalls 60–66,
map/unmap perms-aware, quiesce+teardown rank, fault surface e
attach/detach fail-closed — sem alterar o corpo de
`R0_6_IOMMU_DESIGN.md` e sem ativar qualquer caminho de hardware. Os
gates de maps, faults, recovery, IOTLB per-domain, interrupt remapping,
per-device DTE e passthrough **continuam sem implementação de hardware**;
evidência real de AMD-Vi/VT-d permanece host-gated.

A **Phase 19 (foundation repair) está CLOSED** (faixa aceite
`8713271d..427c7405`, veredicto externo final CONFORMANT `a7351c6`,
fecho `c9f3283`): identidade de caps generation-exact, reclaim
fail-closed rank-ordered, unmap-then-free, fila de reclaim deferido
slot-keyed, epochs do broker, e a fila pequena de findings fechada.
Carry-overs vinculantes e a direção Phase-20 (R0.9, Track C) estão
registados na secção "Phase-19 close-out" no fim deste documento.

**Passthrough, atribuição de device e `iommu-program-confirm` continuam
proibidos** até que R0.6 e R0.7 fechem os gates de maps, faults e recovery
com evidência real de hardware. I.3B continua HOLD (host-gated); o
enablement PI no perfil default está DEFERRED à evidência multi-AP do lado
do owner.

## Limitações, decisões pendentes e atualização

SVM, VMX, plataforma e IOMMU avançam em paralelo; não impor sequência linear falsa. Atualizar gates por evidência real e não iniciar passthrough, active IOMMU ou freeze ABI sem critérios de saída.

## R0.1A completion evidence and next task

The R0.1A host harness passed fourteen deterministic tests on 2026-07-11.
Kernel debug/release plus `bringup-self-tests`, VMX, SVM, and IOMMU feature
builds compiled for `x86_64-unknown-none`. This establishes finite policy
coverage, not runtime proof of SMP or APIC behavior; those remain explicit
R0.1B/R0.10 gates.

## R0.1B evidence and successor gate

R0.1B added finite real-module CSpace/CDT transaction coverage and compiled
kernel self-tests for registry-backed endpoint/notification index reuse. A
temporary-artifact QEMU run reached both its IPC marker and the CNode dispatcher
marker. It does not establish usercopy-backed cap transfer or SMP/TLB behaviour.
The next focused gate is a runtime syscall transfer test with explicit serial
markers; SMP migration and TLB acknowledgements remain separate R0.10 work.

## R0.1B.3 successor gate

The focused runtime syscall-transfer gate passed in a disposable QEMU checkout:
Ring 3 words, capability transfer, usercopy rejection, seven transactional
fault points, and no partial receiver wakeup emitted their dedicated markers.
The next critical-path phase is R0.1C, covering SMP concurrency, wakeups, and
migration under separately defined entry and exit criteria. It must not expand
the VM/device ABI scope.

`SYS_CALL`/`SYS_REPLY_RECV` word-transfer parity is a separate ABI-design gate:
their current argument allocation does not provide the `SYS_SEND` extra-word
pointer. It must not be inferred from the R0.1B.3 SEND/RECV evidence.

## R0.1C: SMP concurrency, wakeups, and migration

**Entry criteria.** R0.1B.3 runtime IPC evidence is recorded; the Git and
`Cargo.lock` baseline is recorded before the phase; and no public ABI, VMM, or
TLB-shootdown acknowledgement work is included.

**Exit criteria.** For each remote wakeup or runnable-thread migration, the
scheduler must either admit the thread to its intended destination or retain a
single runnable source placement. A full remote mailbox or a contended TCB
must not silently lose a thread. Wakeup remains exactly-once and must not make
a thread runnable on two CPUs. Deterministic host regressions, kernel debug and
release builds, and a temporary `-smp 4` QEMU runtime marker must cover the
affected path. TLB invalidation acknowledgements remain R0.1D.

**Out of scope.** New syscall ABI, `SharedFrame`, VMM mapping policy, VMX/SVM,
IOMMU, device work, and `SYS_CALL`/`SYS_REPLY_RECV` expansion.

**R0.1C.1 evidence (complete).** The mailbox contract and static inventory are
recorded in `R0_1C_1_MPMC_MAILBOX_CONTRACT.md`. The host harness uses the public
`heapless::mpmc::Q8` API with unique ID/sequence/checksum messages: exact
capacity, full/empty, wraparound, deterministic interleavings and true host
2P/2C delivery pass without loss or duplication. A disposable feature-gated
`-smp 4` QEMU boot emitted all R0.1C.1 saturation markers and no `#UD`.

**Scope boundary.** The runtime smoke proves a feature-gated AP3-to-BSP queue
delivery and the existing AP3 PULL_TASK IPI wakeup, but not contended-TCB
handling or a successful TCB migration. The former duplicate-live-TCB hook
remains removed. R0.1C is still open: R0.1C.2 must exercise legitimate
scheduler-owned TCBs and explicit cross-CPU wakeup acknowledgements before
R0.1D can begin.

**Historical recommendation.** R0.1C.2 was the required wakeup and migration
gate. Its completion evidence is recorded below; R0.1D remains unstarted.

**R0.1C.2 evidence (complete, 2026-07-13).** Three loader-created Ring 3
TCBs exercised a real notification wakeup, duplicate wakeup containment, both
migration directions, two opposite-direction messages, and a bounded timeout
rollback. Three temporary `-smp 4` QEMU boots emitted all seven R0.1C.2
markers without `#PF`, `#UD`, or panic. The host harness has 38 tests,
including R0.1C.2 ownership and timeout regressions. No public ABI, VMM, TLB,
VMX, SVM, or IOMMU contract changed.

**Current recommended phase.** R0.1D: TLB shootdown with acknowledgments. Do
not start it as part of this closeout.

## R0.1D: TLB shootdown acknowledgment and reclaim (complete bounded contract)

The implementation serializes producers, publishes a full request before
vector 251, requires ACK-mask equality for the fixed online CPU set, and
refuses VMM reclaim after timeout. Three isolated `-smp 4` fixtures passed
local, BSP/AP3, stale-translation, duplicate/stale-IPI, concurrent-unmap and
post-ACK-reclaim markers; `tools/verify-r01d-log.ps1` checks that evidence with
the separate terminal timeout boot that withholds AP3. Do not infer PCID,
INVPCID, ASIDs, hotplug or page-table destruction from this bounded completion.

## R0.1E: base-boot stabilization and TCB fault diagnosis (complete)

R0.1E associates `RIP=0x7005` with the truncated high-half return from
`CapabilitySpace::alloc_object<TcbObject>` and CR2 with the same kernel-stack
underflow. It does not alter user mappings, U/S, NX, or the fixture contract.
The stack has a measured lower bound, the diagnostic walks intended code/stack
mappings before entry, and fault tracing avoids blocking scheduler locks.
R0.1D keeps ACK/reclaim semantics but targets the active/pending CR3 union.

Exit evidence is 44 isolated host tests, debug/release R0.1E builds, three
temporary base boots to LLM and Vision userland, and an isolated R0.1D ACK
regression. Hardware feature gates are compile evidence only. R0.2 is not started.

## R0.2A: MADT topology shadow

R0.2 begins with safe MADT discovery and deterministic bounded topology only.
The exit evidence is an isolated host parser suite, normal kernel feature
builds, and temporary QEMU `-smp 1`, `-smp 2`, and `-smp 4` serial markers
verified by `tools/verify-r02a-log.ps1`. R0.2B remains blocked unless the
shadow comparison is `Match` or a documented `CompatibleDifference`; it must
not infer routing or AP-start policy from R0.2A.

## R0.2A.1: temporal MADT/SMP reconciliation

The post-barrier comparison now proves logical online masks `0x1`, `0x3`, and
`0xf` for temporary QEMU `-smp 1/2/4`. The previous R0.2A mismatch was an
observation before AP startup, not a bootstrap failure. R0.2B remains a future
design phase: it may consume this evidence but must not be implemented here.

## R0.2B: MADT-driven SMP bootstrap (planned, not implemented)

ADR-0003 and `R0_2B_SMP_BOOTSTRAP_PLAN.md` define the proposed 1.0 profile:
serial xAPIC bootstrap of at most four logical CPUs selected from MADT. The BSP
is logical 0; only enabled type-0 APs with `apic_id <= 255` are candidates.
Surplus candidates are capacity-limited, not bootstrap failures; type-9/x2APIC,
high APIC IDs, hotplug, NUMA, routing and timer changes remain excluded.

Absent/invalid MADT or an ineligible BSP selects BSP-only without returning to
legacy fixed targets. Once INIT/SIPI has been sent to a selected AP, timeout or
identity/epoch mismatch is terminal in this profile; degraded post-SIPI
continuation is not authorised. Implementation remains blocked on a complete
`LogicalCpuId` migration, an epoch-bound serial trampoline protocol, a
non-truncated CR3 contract and documented pre-interrupt timing.

## R0.2B-T: host models and tests (complete)

The pure `smp_bootstrap_model` and 23 deterministic `r02b_*` host tests now
cover MADT-driven selection, dense logical IDs, APIC mapping, state/epoch/ACK,
resource ownership, fallback/terminal boundaries, scheduler/TLB/ICR policies,
address validation and the pre-IF deadline contract. They are not wired to
`boot_aps` or runtime subsystems. The deadline recommendation is conditional:
evaluate invariant TSC only after CPUID and calibration evidence; fixed spin
loops are rejected. The next permitted phase is **R0.2B-I.1 — LogicalCpuId and
frozen-topology integration**; it must separately preserve this model contract.

## Deferred phase: Shared-memory ABI and lifecycle

R0.1B.4 is not complete and is not an implementation phase under the current
contract. `SharedFrame` is deferred to a future dedicated shared-memory ABI and
lifecycle phase. That phase must first define legitimate public creation,
authority, mapping and unmap lifecycle, ownership, VMM-side rollback, and the
relationship between capability revocation and already-installed mappings.

Until then, IPC has no authority to create a mapping, select a virtual address,
or modify an address space for `SharedFrame`. ADR-0002 records the provisional
capability-only transfer rule and the missing decisions. No `Frame` to
`SharedFrame` conversion, new right, syscall, or handle type is authorized by
this roadmap update.

## R0.2B-I.1: frozen logical-topology integration (CLOSED in the modern MADT/SMP path)

Feature `r02b-i1-logical-topology` freezes the bounded selected identity map
before `boot_aps`, validates AP identity at Rust entry, and moves scheduler and
TLB IPI boundaries to `LogicalCpuId`. It is closed as part of the modern
MADT/SMP path and its accepted I.3A-F evidence. The exact historical I.1
runtime profile remains validation-only under I.LD.2: its poll budget is not a
production temporal proof and may be classified
`VALIDATION-ENVIRONMENT-LIMITATION` after legal AP progress.

## R0.2B-I.2: serial bootstrap slot (CLOSED in the modern serial bootstrap path)

Feature `r02b-i2-bootstrap-slot` replaces the global AP-ready handshake with
a versioned payload and monotonic attempt state. It is closed in the modern
serial bootstrap path through the accepted I.3A-F state, epoch, and terminal
deadline evidence. The exact historical I.2 runtime profile remains
validation-only under I.LD.2; it must not be silently composed with I.3A-F and
its poll timeout is not a production gate.

## R0.2B-I.3A: pre-IF architectural deadlines (CLOSED via I.3A-F on this backend)

The deadline state machine, pre-INIT BSP-only rejection, and post-INIT
terminal policy are closed on this WSL/KVM backend through the calibrated
invariant-TSC provider in I.3A-F. The isolated CPUID-only profile remains
**BLOCKED-EXTERNAL** here: Hyper-V exposes invariant TSC with
`-cpu host,migratable=off`, but omits CPUID 0x15/0x16. That limitation is a
backend capability gap, not a failure of the closed I.3A-F path. The retained
evidence is `R0_2B_I3A_KVM_EXTERNAL_VALIDATION.md`.

Current production revalidation found a separate post-INIT reliability problem
at `PerCpuInitialized`; it is owned by I.3A-R and does not reopen I.3A-F
frequency-source selection or authorize I.3B.

I.3B is not part of I.3A and remains not authorized.

## R0.2B-I.3A-F.0: HPET prerequisite

Feature `r02b-i3af0-hpet` discovers and validates the ACPI HPET table, freezes
an immutable descriptor, maps a narrow NX supervisor non-cacheable MMIO window,
and exposes a read-only calibration source candidate when firmware has already
enabled the main counter. No TSC calibration, no HPET writes, no PIT, no INIT
side effects. Contract: `R0_2B_I3AF0_HPET_PREREQUISITE_CONTRACT.md`.

## R0.2B-I.3A-F.0W: ACPI PM Timer watchdog

Feature `r02b-i3af0w-pm-timer` parses FADT, freezes a PM Timer descriptor
(SystemIO or SystemMemory), and establishes a read-only pre-IF watchdog with
architectural frequency 3 579 545 Hz and 24/32-bit modular deadlines. Required
before any F.0E temporary HPET enable. Contract:
`R0_2B_I3AF0W_PM_TIMER_WATCHDOG_CONTRACT.md`.

## R0.2B-I.3A-F.0E: HPET temporary enable

Feature `r02b-i3af0e-hpet-temp-enable` performs a BSP-only temporary ENABLE_CNF
transaction under the F.0W PM Timer watchdog, then restores the exact config
snapshot. No TSC frequency. Contract: `R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_CONTRACT.md`.

## R0.2B-I.3A-F: HPET calibration of invariant TSC (CLOSED)

Feature `r02b-i3af-hpet-tsc-calibration` measures invariant-TSC frequency against
a temporary HPET enable (F.0E) when CPUID 0x15/0x16 are absent. Final clock remains
`BootstrapClock::InvariantTsc`. The accepted close-out is host 167/167, synthetic
verifier 14/14, three KVM Success runs each at `-smp 1/2/4`, nine pre-INIT
faults, three I.3A post-INIT faults, and the specified R0.1C.2/R0.1D/R0.1E
regressions. Contract: `R0_2B_I3AF_HPET_TSC_CALIBRATION_CONTRACT.md`.

## R0.2B-I.LD: legacy bootstrap deadline disposition (ARCHITECTURE CLOSED; no runtime implementation)

The exact historical I.2/I.1/A.1 profiles retain their bounded
`LegacyBootstrapDeadline(100_000)` poll protocol. Its budget is not physical
time and cannot distinguish a stopped AP from a delayed vCPU on WSL/KVM. The
rejected corrective must not be revived by adding I/O delay, fixed counts, or a
clock to an exact legacy profile. Decision **C** is recorded in
`R0_2B_ILD_LEGACY_RUNTIME_POLICY_HANDOFF.md`: historical exact-profile runs are
validation-only and are not a production gate for the modern I.3A-F path.

## R0.2B-I.LC: A.1 selected-target cardinality corrective (CLOSED)

The exact R0.2A.1 profile derives AP boot targets from the immutable
`r02a1_configure` selected-mask/APIC snapshot (bit test over logical IDs, never
`count_ones()` as a range). `-smp 1` yields zero AP attempts; `-smp 2` only
logical 1; `-smp 4` logicals 1–3. Contract:
`R0_2B_ILC_A1_SELECTED_TARGET_CARDINALITY_CONTRACT.md`. Handoff:
`R0_2B_ILC_A1_SELECTED_TARGET_CARDINALITY_HANDOFF.md`.

Formal status:

```text
R0.2B-I.LC implementation: CLOSED
A.1 selected-target cardinality: CLOSED
A.1 exact historical smp=4 runtime: VALIDATION-ENVIRONMENT-LIMITATION under
I.LD.2; not a production blocker
```

## R0.2B-I.3A-R: post-INIT architectural deadline reliability corrective (superseded by R2)

The current production I.3A-F runtime is not stable at `-smp 2/4`: it can
terminally time out at `PerCpuInitialized` and observe late AP Online
publication. I.3A-R described the required diagnostic and containment
corrective; **R0.2B-I.3A-R2** implements the linearizable form of that
corrective (single epoch-state CAS authority with deadline arbitration).
Handoff: `R0_2B_I3AR_POST_INIT_DEADLINE_RELIABILITY_HANDOFF.md`.

## R0.2B-I.3A-R2: linearizable post-INIT admission (CLOSED — formal close-out review 2026-09-07, PLAN-PHASE11 11.5)

Feature `r02b-i3ar2-linearizable` makes post-INIT admission linearizable via a
single packed `EpochStateWord` CAS authority (56-bit AttemptEpoch + 4-bit
ApBootState + 4-bit TerminalCause). Each AP's Online admission is a separate
serialized attempt; the BSP arbitrates deadline expiry and quarantines the slot
as terminal. The 250 ms deadline is unchanged. Accepted evidence: host
invariants (217/217), synthetic verifier 16/16, normative boot matrix
smp=2/4 ×3, fault matrix 8/8 (terminal / helping / late-AP / calibration),
production regressions (r01d-runtime, r01d-timeout, r01e; r01c2 documented
blocked), and the compile/static forbidden-surface audit. Handoff:
`R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md`.

Formal status:

```text
R0.2B-I.3A-R2 implementation: CLOSED — formal close-out review 2026-09-07
R0.2B-I.3A post-INIT linearizable admission: CLOSED — formal close-out review 2026-09-07
```

Close-out review notes (PLAN-PHASE11 11.5 C2): the handoff was read
against the accepted evidence — all 13 closure criteria are mapped in
`kernel/logs/r02bi3ar2/FINAL_AUDIT.txt`. Host invariants 217/217
(r01a-host), synthetic verifier 16/16, normative boot matrix smp=2/4 ×3
Success with exact AP counts and whole-token masks, fault matrix 8/8
(terminal / helping / late-AP / calibration), production regressions
r01d-runtime / r01d-timeout / r01e PASS, and the compile/static
forbidden-surface audit clean (Cargo.lock unchanged; forbidden files
empty diff; smp.rs additions all cfg-gated). Named residual openings,
recorded and not silently pending: (i) smp=1 ×3 runs are clean BspOnly —
an external classification (the pre-existing I.LC/I.1
`selected_count()==1` compatibility gate; the R2 early-return is a
byte-faithful replica), not an R2 defect; (ii) r01c2 remains
documented-blocked under its external classification (fixture-registered
contract) — accepted as part of the evidence set, not a missing gate.

## R0.2B-I.3B (NOT STARTED / not authorized)

I.3B must not start until I.3A-F remains green on its accepted matrix and the
remaining production regression gate is explicitly reviewed. I.LD exact
historical polling is not itself a production blocker under the approved
validation-only policy; it remains separately recorded and must not be hidden
by composing I.3A-F into a legacy feature set.

The current entry-gate review is **HOLD — R2 baseline, 2026-09-05**:
`R0_2B_I3B_ENTRY_GATE_REVIEW_R2_BASELINE.md` re-reviews the original rejection
against the in-tree R2 corrective (`r02b-i3ar2-linearizable`). R2 compiles,
passes host invariants (931/0/19), passes the verifier contract (16/0), and
the TCG fail-safe correctly falls back to BSP-only on `MissingInvariantTsc`.
The verdict remains HOLD because fresh multi-AP KVM runtime evidence is
host-gated and cannot be reproduced in the QEMU/TCG sandbox. The original
rejection (`R0_2B_I3B_ENTRY_GATE_REVIEW.md`) is retained for audit history.
The dense `legacy_boot_cpu_count` list is intentional I.1 compatibility debt
and the central implementation objective of I.3B, not a pre-I.3B blocker. This
remains distinct from I.LD historical validation limitations.

## Status tail — Phase-13 currency refresh (2026-09-08)

This section records the post-Phase-12 position; the accreted evidence
sections above are preserved, not rewritten.

| Item | Position |
|---|---|
| R0.2B-I.3A-R2 | **CLOSED** — formal close-out review 2026-09-07 (Phase 11 step 11.5; see the dedicated section above). |
| R0.2B-I.3B | **HOLD** — host-gated; needs fresh multi-AP KVM runtime evidence not producible in the QEMU/TCG sandbox. |
| R0.5 | **RATIFIED-AMENDED (§7.4) + IMPLEMENTATION CONFORMANT — AS FIXED (§7.5, 2026-09-09)** — Phase 14 landed the object model (`kernel/src/vm.rs`), syscalls 50–59, the §9 teardown machinery inside `destroy_cspace`, and the `vmm_smoke` Ring-3 skeleton; the §7.5 post-implementation review found four defects against the ratified text (F-14-A..D — quarantine-keeps-object semantics, successful-entry currency records, SVM Parked-detach, park-gate rollback completeness), all fixed in `118710b` (14.4.1) with no contract amendment. Verdict trail: §7.2 (`b342be9`) HOLD on §1.5 → Phase 13 §9 protocol → §7.3 HOLD on R-13-1..3 → 13.5 landed them → §7.4 RATIFIED-AMENDED (A-13-1..3) → §7.5 implementation verdict. Named deferrals stand (forced-exit doorbell §9.4, live-`Vm`-count shutdown §9.6, cross-CPU `vmclear` doorbell — quarantine keeps the object meanwhile). Host-gated: real `vmlaunch`/`vmrun`, INVEPT/ASID flush, multi-AP teardown — no real-CPU runtime evidence. |
| Phase 9 | IPC copyout totality (C3 residual); VMX launch-state hardening (F-E3-1/2); D2 write-in-place storage path (ADR-0008). CLOSED. |
| Phase 10 | Reply-fastpath copyout-free gates; C2 PI verdict RATIFIED-AMENDED (donation core first, ordering a sub-gate); D3 multi-sector streaming + separate VFS server (ADR-0009). CLOSED at sandbox fidelity. |
| Phase 11 | `pi-inheritance` donation core + `pi-inheritance-order` delivery ordering implemented under non-default gates; registry reply-failure hardening; F-E3-3/4/5 dispositions recorded; I.3A-R2 CLOSED; PI default-profile enablement DEFERRED to the architect (host-gated multi-AP evidence). CLOSED. |
| Phase 12 | R0.5 ratification readiness: backend mapping audit (§8, F-12-1..5), VmExit coverage (§8.3) + host decode skeleton, capability-rights policy note + teardown composition audit (§8.4, gaps G-B3-1..5), ADR-0010 **RATIFIED-B** (CALL/REPLY_RECV word asymmetry is the final contract), D3 deferral Adenda C2. CLOSED; R0.5 left UNRATIFIED with the named path executed by Phase 13. |
| Phase 13 | Design-only teardown-protocol phase — see the R0.5 row. The implementer does not mark R0.5 ratified; the verdict is the architect's. |
| Phase 14 | R0.5 implementation per the ratified contract: 14.1 object model + authority-gated creation (CapTypes 14–16, syscalls 50/51/59); 14.2 guest-memory + control-plane ops (54–58); 14.3 run/pause + §9.4 entry contract (52–53) with the 14.3.1 evidence remediation; 14.4 §9 teardown machinery; 14.4.1 conformance fixes from the §7.5 review; 14.5 `vmm_smoke` Ring-3 skeleton; 14.6 closure. CLOSED — implementation CONFORMANT AS FIXED (§7.5); runtime hardware evidence remains host-gated. |
|| Phase 15 | AMD-Vi/IOMMU audit (`R0_6_AMDV_I_AUDIT.md`) + design questions and dispositions. CLOSED — design-only; no runtime implementation. |
|| Phase 16 | R0.6 IOMMU design ratified-amended (`R0_6_IOMMU_DESIGN.md`) with DQ-1..5 resolutions, A16-D-1..13, A-16-5 clause, and F-15-x dispositions. CLOSED — design-only; ratified body must not be altered. |
|| Phase 17 | Track-A R0.6 prerequisites: stable `DeviceId`→BDF identity (17.1, 4c4527a), pure `IommuAssignmentPolicy` evaluator (17.2), and `DeviceBroker::may_be_assigned` lifecycle gate with honest `'static` provenance (17.3). CLOSED — predicates-only; no `IommuManager` calls, no DTE programming, no passthrough; maps/faults/recovery/IOTLB/IR still implementation/hardware-gated. |
|| Phase 18 | R0.6 implementation per the ratified-amended contract: 18.1 `DmaDomain` cap + creation, 18.2 map/unmap, 18.3 quiesce + teardown, 18.4 fault surface, 18.5 attach/detach contract (resolved by architect amendment A-18-1 with broker-token authority presentation), 18.6 closure. CLOSED — contract path in code (1057/0/19 host tests, 19 doctests); all hardware transitions (DTE/context, IOTLB, IR, real faults, passthrough) remain host-gated. |
|| Phase 19 | Capability/DMA foundation repair under external adversarial audit (`AUDIT-EXTERNAL-2026-09-10.md`, 17 findings F-1..F-17): dual-generation capability identity (`RegistrySlot`/`ObjectHandle`, `cap_usable` at every use-side resolver), rank-ordered generation-authoritative reclaim, unmap-then-free with translate-before-unmap, slot-keyed deferred-reclaim queue with epoch+pending atomic, ratified claim→release→quiesce→revalidate→free drain shape, broker token epochs (device attachment / domain registry-slot / domain broker-token) with terminal `Failed` lifecycle, ABI argument-order pin, fail-closed detach polarity, release-active IOMMU window validation, PI lock-order and unlink atomicity, test-honesty coverage. Three external reviews (HOLD → corrective cycle → HOLD → second cycle → CONFORMANT at `a7351c6`). CLOSED — accepted range `8713271d..427c7405`; all evidence host software-model. Binding carry-overs: G-19-1 (IF=1 non-IRQ reclaim context — ruled in PLAN-PHASE20 R-20-1: dedicated reclaim thread, implementation deferred to the `iommu-program` phase), G-19-2 (frame-unmap cross-CPU shootdown evidence; guest EPT/NPT half hardware-gated), C2-N1 (never-registered vs destroyed VSpace), A-18-a/c and F-8 (bound to real post-IR attach/fault paths — no stubs). |

## Phase-19 close-out and Phase-20 direction (2026-09-12)

Phase 19 closed CONFORMANT (`a7351c6`). Track D's software surface is
now evidence-backed through the domain lifecycle; its remaining work is
hardware-bound (post-IR attach, fault delivery, DTE/IOTLB programming)
plus the G-19-1/G-19-2 carry-overs absorbed by Phase 20.

**Phase 20 — R0.9 convergence gate (Track C): CLOSED CONFORMANT.**
Verdict trail: external audit `c3a9189d` HOLD (F-20-1..F-20-10 over
the previously-unaudited IPC/SCHED/MM surface) → corrective cycle
20.6a–g → C1 re-review `cc2724f` CONFORMANT-WITH-FOLLOW-UPS → NF-C1-1
structural-atomicity fix `1732597d` → C1F re-review `9c5ef7a`
CONFORMANT. **All R0.9 invariants evidence-backed** (CAP/IPC/SCHED/MM
rows; IPC-003/004 closed with no residual caveat). ABI amendment
A-20-1 added `SYS_ERR_OBJECT_DESTROYED` (one discriminant, both twins,
gated) under architect review. Accepted range `707ba970..1732597d`.
Residual carry-over (unchanged, hardware-bound): G-19-1 (R-20-1 ruled:
dedicated reclaim thread, impl deferred to `iommu-program`), G-19-2b
(EPT/NPT shootdown), A-18-a/c + F-8 (post-IR attach/fault).

**Next candidates:** R0.7 (VT-d design, mirroring the Phase 15/16
AMD-Vi pattern — host-doable) or R0.10 (SMP/concurrency hardening —
partially host-gated on I.3B KVM evidence; the lock-order and stress
portions are not). With R0.9 closed, the C-track remainder for ABI
freeze (R0.12, needs C+E) is R0.10 plus Track E services work.

**Phase 21 — R0.10 (SMP/concurrency hardening): CLOSED CONFORMANT**
(`d75a669f`, 2026-09-14). The normative contract
`docs/ring0/R0_10_CONCURRENCY_CONTRACT.md` ratifies the partial lock
order (61 verified edges, 8 forbidden classes absent), the five
cross-CPU protocols, and the lifecycle state machines. The
adversarial cycle found and closed F-21-2-1 (migration publish now
happens-after the deferred register save — r01c2 `-smp 4` green) and
F-21-4-1 (idle-slot migration guard), plus lifecycle-transition doc
gaps and the source-pin harness hygiene. Accepted range
`707fd3f4..78abe4a4`. Honest boundary: TCG `-smp` markers prove
protocol completion, not contention freedom — real multi-AP
contention (XCPU-7) and IRQ-at-IF=1 (L-IRQ-1) remain KVM-gated under
the I.3B HOLD; the ≤4-CPU profile is unchanged. Carried open:
`LAST_SWITCHED_OUT` unguarded for `cpu>=4` on the raw-APIC path
(pre-existing, out of audited scope).

**C-track status for R0.12:** R0.9 + R0.10 both closed at the
software/TCG boundary. Remaining before ABI freeze: Track E
(Ring-3 services/ABI work) and the host-gated evidence tails.

**Phase 22 — Track E (Ring-3 ABI contract + surface audit): CLOSED
CONFORMANT** (`REVIEW-EXTERNAL-PHASE22-C1-2026-09-16.md`, 2026-09-16).
The normative Ring-3 contract `R0_E1_RING3_ABI_CONTRACT.md` is
ratified: syscalls 0–69, register conventions incl. the explicit
deviation list (R14 out-ptr, R15 deadline), error taxonomy, rights +
cap types, boot capability environment, fault + notification models,
lifecycle, versioning + stability classification (R-22-1: normative
for conformance, not a freeze — R0.12 remains the freeze gate after
C+E). The wrapper-fidelity audit fixed four real bugs
(`ipc_receive_zero_copy` R14, `ipc_call` garbage outputs, VM
error-band holes, `CapType` realignment). External adversarial audit
`e28a6a57` returned HOLD → corrective 22.4a–e → C1 re-review
CONFORMANT. Gating finding F-22-11 (CRITICAL, architect-filed during
scoping): `IA32_FMASK` masked only IF — Ring-3 `std` reversed the
usercopy `rep movsb` into a kernel-corruption primitive; fixed at
`0x47700` + `cld` at both entry doors (syscall entry AND
`isr_common_stub` — IDT delivery does not clear DF in hardware).
Honest boundary: QEMU-TCG clears DF regardless of FMASK, so the
primitive is not demonstrable under emulation — the fix stands on
SDM semantics + pins for real hardware. Accepted range
`ab9f3f11..722b46f1`.

**Track-E position for R0.12:** the ABI surface now has a
ratified-normative contract the freeze will consume; the remaining
Track-E work is the Ring-3 services build-out (driver domains/VMM,
R0.8-facing), including the F-22-9 wrapper-coverage deferral.
Carried open: F-22-12 residual invariant (22.4b): handlers reachable
in the syscall-exit window must not perform gs-relative memory
access; F-22-1 deferral (ADR-0010 register-only replies).

**Phase 23 — R0.8 design CLOSED 2026-09-17, contract ratified
(external C2 verdict CONFORMANT).** Deliverables:
`docs/ring0/R0_8_SURFACE_AUDIT.md` (evidence base, GAP-23-1..9),
`docs/ring0/R0_8_DRIVER_DOMAINS.md` (normative: ownership model,
`SYS_DEVICE_CLAIM` semantics, DDENV + inventory publication, GCP-6
indeterminate-revoke lifecycle, singleton IRQ rule, `Authority` cap
grant classes, INV-DD-1..14, TCB split), R0_E1 amendments
(`SYS_DEVICE_CLAIM`=70 block 70–79 Provisional, `SYS_ERR_DEVICE_*`=
MAX-11..15, `CapType::Authority`=18, ownership+singleton gates on
rows 1/3/7/21/22/32/33/34/36/47/50/60 incl. the IPC-deposit channel),
`decisions/ADR-0011-device-claim-and-authority.md`. One corrective
cycle (C1 F-23-01: IPC delegation gate) closed and verified.
Contract-ahead-of-code — implementation is Phase 24.

## Phase-28 close-out and Phase-29 direction (2026-09-20)

**Phase 28 — R0.8 Track-E continuation (Ring-3 service machinery):
CLOSED.** The claims-free service domain landed: `vfs` as an ordinary
`DRIVER_DOMAINS` entry with `requests=&[]` riding
`spawn_driver_domain` + the `DOMAIN_SERVICE_*` band (96..102) and
domain↔domain IPC on the reply-bound door wire — the milestone profile
green on TCG (`chains=ARBVCP`, intremap ×{0,1}). Three real IPC
corrections the scaffolding had hidden were closed inside the phase:
the `reply_owed`/`reply_thread` split (a serving thread's nested
SYS_CALL no longer clobbers the owed binding), the reply-validation
pairing on both delivery paths, and the `wait_seq` alias fix for
same-window deadline arms — plus the F-12 armed-deadline correction,
the 28.6 agent endpoint-decay fix, the 28.7 lifecycle teardown, and
the 28.8 review-majors corrective. Suite 1714/0/19 + 19 doctests at the
phase base (`cf7216e`).

**Phase 29 — the LDD pivot (in flight).** R-RM-1 adopted
(`PLAN-ROADMAP-PHASES-28-42.md`): no new native device drivers — every
new device class arrives via a Ring-3 VMM running stock Linux with the
device passed through, publishing on the same D3 service wire. Track B
(hypervisor) reopens for the Ring-3 path only.
`kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` (the LDD charter,
R-LDD-1..9) is **RATIFIED** (architect, 29.1 merge `d74f3ee`). BLK-CONF
v1 — `conformance/blk/` + `blk-tcg-client` on the reply-bound domain
wire — is the executable CRIT-DECAY (d) oracle, green on H+T (10/10
host, N=3 × intremap{0,1} TCG `pinned_match`, `verdict=PASS`). DQ-29-1
answered on-box: QEMU TCG advertises `svm`+`npt` but **not**
`nrip-save`, and the SVM run arm's NRIPS precondition is fail-closed
(P29-R5) — every Ring-3 `vmrun` runtime leg is **class K** (AMD
nested-KVM box, provisioning user-owned); TCG carries the fail-closed
refusal leg only (PASS-by-refusal). The K legs — real `vmrun` exit
matrix, host-tick `ExternalInterrupt` preemption pin (DQ-29-8), live
pause/teardown — are parked with exact invocations at
`kernel/logs/r29-k/` and execute as a `29-k` evidence step when the box
lands. The I.3B HOLD is unchanged (same missing K substrate).

## Phase-29 close-out and Phase-30 direction (2026-09-20)

**Phase 29 — the LDD pivot: CLOSED.** The corrective lane 29.7a–d
merged (`fc4233f`): F-29-01 `EFER.SVME` cold-boot arming, F-29-02
honest door-wire observability, F-29-03 demand-based band budget, and
the 29-rev notes dispositions (F-29-04/05/07) all landed — the plan's
"closed pending 29.7" condition is met.

**Phase 30 — the pre-K contract+mechanism phase (in flight).** Every
Ring-3-VMM prerequisite that is host/TCG-provable lands now; every
guest-instruction leg stays K-parked. T-evidenced under TCG: the
A-29-1 `SYS_VCPU_REGS` register door (**row 71** — scalars in/out over
a closed `VcpuReg` space, create-authored guest defaults per
DQ-30-1(b)) and the A-30-2 `SYS_GMEM_MAP_RANGE` bulk map (**row 73** —
interval-compact tracker, ratified prefix-commit semantics; the TCG
ceiling of 976 pages ≈ 3.81 MiB was accepted as the DQ-30-6 honesty
row — bootstrap-untyped capacity, not the door). Also landed: the
`vbridge` VB1 frozen wire contract (PROPOSED for ratification per
DQ-LDD-1), the guest-boot artifact builders (`vmm_smoke/src/boot/*` +
`BOOT-SPEC.md`), BLK-CONF v2 additive hardening (+11 cases, findings
recorded not papered), and the 30.6 Vm-family door sweep —
`SYS_VM_INJECT_INTERRUPT` callable leg (acceptance/ordering only;
runtime effect K-parked — discharges the F-22-9 coverage gap),
never-entered `SYS_VCPU_PAUSE`, ordered `SYS_GMEM_UNMAP` + re-unmap
refusal, and §9 teardown of a never-entered Vm with §9.5 currency
cleanliness (refused RUN + refused lifecycle ops write no records —
the P29-R5 pin extended; `kernel/logs/r30-6/`). The K legs carry
verbatim into `kernel/logs/r30-k/NOTES.md` — K-1..K-4 plus the A-29-1
full traversal (`Cpuid→Io→Msr→Msr→Npf→Halt`, now answerable through
row 71) and the K-5 map-range live-map sanity leg. **Buildroot→Alpine
wording correction:** the checked-in guest payload is Alpine
`linux-virt` 6.6.14 + a hand-made `init`-only initramfs, not a
"Buildroot pair" — corrected here and noted on
`docs/phase-11_5-linux-guest-payload.md`; the `-virt` flavour already
carries virtio-pci/vsock (Phase-31 prerequisite).

## Phase-30 close-out and Phase-31 direction (2026-09-20)

**Phase 30 — the pre-K contract+mechanism phase: CLOSED.** The 30-rev
internal review returned SOUND (0/0/0/10n) and merged at `e94a773`
(`REVIEW-INTERNAL-PHASE30-2026-09-20.md`), with the N1/N2 note-fix at
`d58a0ac`; host suite 1812/0/19 + 19 doctests at phase base. Delivered:
the A-29-1 register door (`SYS_VCPU_REGS`, row 71) and A-30-2 bulk map
(`SYS_GMEM_MAP_RANGE`, row 73) — both TCG-evidenced as door mechanics,
runtime effect K-parked — the ratified VB1 frozen wire
(`VBRIDGE-CONTRACT.md` + `shared/src/vbridge_contract.rs`), the
guest-boot artifact builders (`vmm_smoke/src/boot/*`), BLK-CONF v2
additive hardening, and the 30.6 door sweep with §9.5 currency
cleanliness. Every guest-instruction leg stayed K-parked in
`kernel/logs/r30-k/NOTES.md`.

**Phase 31 — the paravirtual-transport phase (in flight).** The
K-gated reconciliation of the roadmap's P31 (`PLAN-PHASE31.md`): the
virtio-pci transport + split-virtqueue engine + `GuestMem`, the
virtio-console and virtio-vsock device models (`vmm_smoke/src/virtio/`),
the P31-R8 hostile-input suite gating them, and the VB1 codec harness
(`vmm_smoke/src/vb1/`) over the ratified wire — all host-pinned
(evidence class H); every guest-instruction leg stays K-parked in
`kernel/logs/r31-k/NOTES.md` (r30-k legs carried verbatim). No new ABI
row is allocated (A-31-0 verified); `MAX_IO_INTERCEPTS` 16→64 is the
sole kernel-surface disposition (DQ-31-1(a)). The phase also lands the
open-finding correctives: F-30-05-1 provider fix + the ratified
A-31-BLK `D3_OP_CLOSE`/pull-lapse wire text (BLK-CONF v3, 28/28 on
TCG), and the N6+F-30-06-1 bounded-resource teardown pair. The boot
milestone stays re-sequenced to the first K-capable phase (DQ-30-8);
the `vbridge` daemon + `tools/linux-guest/` recipe carry there
(DQ-31-8).

## Phase-31 close-out and Phase-32 direction (2026-09-21)

**Phase 31 — the paravirtual-transport phase: CLOSED.** The 31-rev
internal review returned REVISE (0C/2M/6m/6n —
`REVIEW-INTERNAL-PHASE31-2026-09-20.md`) and the corrective lane 31.10
merged (`bb58374`, merge `8fab519`): vsock shell-aware indirect-chain
consumption (M-31-1), pend-saturation `NEEDS_RESET` (M-31-2), the four
minor closes, and the TCG raw-log commit convention restored
(`kernel/logs/r31-10/`). Host suite 1952/0/19 + 19 doctests at the
Phase-32 base. Delivered host-side (class H): the virtio-pci transport
+ split-virtqueue engine + `GuestMem`, the virtio-console and
virtio-vsock models (`vmm_smoke/src/virtio/`), and the VB1 codec
harness (`vmm_smoke/src/vb1/`) over the ratified wire — plus the
F-30-05-1/A-31-BLK corrective (BLK-CONF v3 28/28 on TCG), the
N6+F-30-06-1 bounded-resource pair, and `MAX_IO_INTERCEPTS` 16→64.
Every guest-instruction leg stayed K-parked in
`kernel/logs/r31-k/NOTES.md` — carried verbatim into `r32-k`.

**Phase 32 — the passthrough-mechanism phase (in flight).** The other
half of the LDD thesis (`PLAN-PHASE32.md`): the `vmm` claims a real
PCI endpoint exactly as `virtio_blk_driver` did — the e1000
`0000:00:02.0` (P32-R2/DQ-32-3, displaces no provider) — and hands it
to a guest. Landed mechanisms: **A-32-1 `SYS_GMEM_MAP_IOMEM` (row
74)** — claim-minted IoMem pages guest-mapped as UC NPT leaves
(`NptPerms` gained memory-type bits, DQ-32-2) — and **A-32-4
`SYS_DEVICE_CFG` (row 75)** — the config-space read/masked-write door
with the dual handle resolution (working entry + tagged-inert
packed-target decode, DQ-32-8); join-time real-inventory BAR authoring
(per-page `len=0x1000` slices ≤`MAX_MMIO_WINDOWS`, read-only probes,
DQ-32-6) and the GSI-11 freeing relocation `DECLARED_TEST_DEVICE_IRQ`
11→5 (DQ-32-7(a)); the `vmm_smoke/src/pt/` passthrough device model —
config-space shadow + whitelist + drop histogram (P32-R4), BAR mirror
over `GMEM_MAP_IOMEM` (P32-R3), the RAM-backed IOAPIC INTx chain
(P32-R6), INV-PT-1 bookkeeping (P32-R5), and the teardown orderer
(32.6). T-evidenced under the `pt` TCG profile
(`tools/run-r32-pt-tcg.sh`, both IR postures): the full claim set
minted + DDENV-corroborated, the real e1000 `STATUS` read through the
vmm's own IoMem mapping, the door's typed refusals exercised, and the
honest attach verdict recorded verbatim — `attach=never` with the real
gate named (`VirtioDevice entry not found` at tagged-inert handle
resolution, upstream of the §6.5 `Blocked` — P32-R9/DQ-32-5; the PCIe
cap-chain/topology evidence work is the recorded Phase-33-or-37
candidate). The guest-observation legs 32-K1..32-K5 — bare-payload
`STATUS` read at the guest-chosen GPA (the phase's exit criterion),
the INTx chain end-to-end, the attach status question, the UC-leaf
read-back, live-guest teardown/re-claim — are K-parked run-ready in
`kernel/logs/r32-k/NOTES.md`, self-labeled not-evidence (P32-R8).

## Phase-32 close-out and Phase-33 direction (2026-09-21)

**Phase 32 — the passthrough-mechanism phase: CLOSED.** The 32-rev
internal review returned SOUND (0C/0M/2m/4n —
`REVIEW-INTERNAL-PHASE32-2026-09-21.md`); host suite 2037/0/19 + 19
doctests at phase base `1db55ec`. Delivered: the A-32-1
`SYS_GMEM_MAP_IOMEM` door (row 74 — claim-minted IoMem pages guest-map
as UC NPT leaves) and the A-32-4 `SYS_DEVICE_CFG` door (row 75 —
config-space reads + masked `PCI_COMMAND` writes with the dual handle
resolution); join-time BAR-window authoring; the GSI-11 relocation;
the `vmm_smoke/src/pt/` passthrough device model (cfg-space shadow +
whitelist + drop histogram, BAR mirror, RAM-backed IOAPIC INTx chain,
INV-PT-1 bookkeeping, teardown orderer); TCG pt evidence under both
IR postures with the honest `attach=never` verdict recorded verbatim.
The review's minors were dispositioned at Phase-33 execution: m-32-1/
m-32-2 corrective at 33.2 (checked-add `BarRangeOverflow`; surviving-
suffix residual on `unmap_bar` refusal), n-32-3 absorbed at 33.2,
n-32-1/n-32-2 recorded as conventions at 33.5, n-32-4 no-action. The
32-K1..K5 guest-observation legs stayed K-parked in
`kernel/logs/r32-k/NOTES.md` — carried verbatim into `r33-k`.

**Phase 33 — the driver-grade surface phase (in flight).** The
K-gated reconciliation of the roadmap's real-driver phase
(`PLAN-PHASE33.md`): the §6.5 broker-evidence pipeline — the PCIe
cap-chain walk (`kernel/src/pci/capchain.rs`) authoring typed
`ChainVerdict` records onto `DeviceResources.sec65` at join and the
claim path consuming them (33.1); the e1000 driver-coherence surface
(33.3) — per-page IoMem mint over the real BAR extent
(`MAX_CLAIM_IOMEM_PAGES=72`, `MAX_CLAIM_WINDOW=76`), the curated
cfg-shadow excision (MSI/MSI-X spliced from the guest cap chain,
`CapHidden` journaled, `DropClass::Excised`, BAR1/BAR3
unassigned-zeroed, `PCI_EXP` real-and-read-only), and BAR2's I/O door
deny-and-documented (`BarIo` — the record is honest, the door stays
closed); the TCG pt re-leg on the grown claim window (slots 40..110;
the `ptvblk` variant claiming `0x1800` at base 120 under
`tools/run-r33-pt-tcg.sh`) and the claim→broker-issuance bridge
(33.4/33.4b) — `Unprovisioned`/`Revoked` admit iff a live claim binds
the device to the same owner root at its recorded generation. The
honest frontier the phase ended at: under `intremap=1` the vblk
attach clears claim, issuance, and the IRTE gates and halts verbatim
at `re-point 00:03.0 2→3 refused (not quiesced)` — PHASE4's
boot-transport provision already holds `00:03.0` in kernel DMA
domain 2; the boot-attachment quiesce/detach protocol is the named
Phase-34 carry. The guest legs — the promoted 32-K set plus the new
driver-grade legs 33-K1 (stock `e1000e` probe), 33-K2 (the literal
blk-provider chain), 33-K3 (teardown/re-claim under the driver-grade
model) — are K-parked run-ready in `kernel/logs/r33-k/NOTES.md`,
self-labeled not-evidence (P33-R1), pending 33-rev sign-off and the
AMD box. Phase-34 direction: the quiesce/detach leg that unblocks
`attach=Ok`, then the K execution of the recorded set.

## Phase-33 close-out and Phase-34 direction (2026-09-21)

**Phase 33 — the driver-grade surface phase: CLOSED.** The 33-rev
internal review returned SOUND (0C/0M/2m/4n —
`REVIEW-INTERNAL-PHASE33-2026-09-21.md`); host suite 2121/0/19 + 19
doctests at phase base `c9e6a28`. Delivered: the §6.5
broker-evidence pipeline — the PCIe cap-chain walk authoring typed
`ChainVerdict` records onto `DeviceResources.sec65` at join (33.1);
the e1000 driver-coherence surface — per-page IoMem mint over the
real BAR extents, the curated cfg-shadow excision (MSI/MSI-X spliced
from the guest cap chain, `DropClass::Excised` as the 8th class),
BAR2's `BarIo` deny-and-document (33.3); the grown claim window
40..110 + the `ptvblk` vblk-claim variant at base_slot 120 (33.4);
the claim→broker-issuance bridge — `Unprovisioned`/`Revoked` admit
iff a live claim binds device → same owner root → recorded
generation (33.4b). All review minors/notes closed at the 33.6
corrective. The honest frontier the phase recorded — `re-point
00:03.0 2→3 refused (not quiesced)` against PHASE4's
boot-transport binding in kernel DMA domain 2 — became Phase 34's
scope. The guest legs 32-K1..K5 + 33-K1..K3 stayed K-parked
run-ready — carried verbatim into `kernel/logs/r34-k/NOTES.md`.

**Phase 34 — the boot-attachment handoff phase (in flight —
milestone landed).** `PLAN-PHASE34.md`: the claim-authorized release
of PHASE4's capless boot-held DMA binding inside
`SYS_DMA_ATTACH_DEVICE` — `release_held_binding` seated after
issuance + the capless survey and before the re-point, the
manager-side liveness gate (`mappings` empty AND `queue_armed`
false) refusing live bindings typed, `[P34-RELEASE]` journaled,
park-in-blocked on post-release failure (DQ-34-1(a) .. DQ-34-4(a)).
**The milestone landed at 34.3** (TCG `ptvblk` + `intremap=1`, 3/3
deterministic): `[P34-RELEASE] bdf=0000:00:03.0 old_did=2
new_did=0` → `context programmed did=3` → `pt vblk attach=Ok` →
`pt vblk detach=Ok`; under `intremap=0` the IRTE gate still refuses
first (`rc=0xfffffffffffffff9`, `p34_release_count=0` — the
side-effect-free-refusal pin). 34.4 closed the dispositions
(DQ-34-5(a) stub-TCB budget overflow accepted; DQ-34-6(i)
serial-interleave retry convention). The roadmap's *own* Phase-34
text — the LDD `net` provider + the N1 frame-service contract — is
deferred per the plan's carries: recorded verbatim, K-gated, as
**34-K1** in `kernel/logs/r34-k/NOTES.md`; this phase lands the
boot-attachment prerequisite that milestone presumes. Phase-35
direction per the roadmap: the live-boot-binding drain +
fault-probe handoff (35.3 — the P34-R2 liveness gate refuses rather
than approximates) and the G-19-1 reclaim thread (35.4); the AMD
nested-KVM box still gates every guest-observing leg (DQ-29-1).

## Phase-34 close-out and Phase-35 direction (2026-09-21)

**Phase 34 — the boot-attachment handoff phase: CLOSED.** The 34-rev
internal review returned SOUND (corrective landed — M-34-1
`GateIrteLease`, m-34-1 park unstamp, m-34-2 orphan reclaim,
n-34-1..4); host suite 2157/0/19 at phase end. Delivered: the
claim-authorized release of PHASE4's capless boot-held DMA binding
inside `SYS_DMA_ATTACH_DEVICE` (`release_held_binding` seated after
issuance + the capless survey and before the re-point; the
manager-side liveness gate — `mappings` empty AND `queue_armed`
false — refusing *live* bindings typed `UnsafeToEnable`), the
`[P34-RELEASE]` journal, park-in-blocked on post-release failure,
and the 34.3 milestone (`pt vblk attach=Ok`/`detach=Ok` 3/3 under
`intremap=1`; `intremap=0` refuses `rc=0xfffffffffffffff9` with the
boot binding byte-identical). Carries closed: the edge cases
dispositioned (claim-revoke mid-window unreachable under the single
`CAP_SPACE.lock()`; boot-domain re-attach impossible — capless, no
`DmaDomainObject` can name it); `34-K1` recorded the roadmap's
N1/net-provider milestone verbatim, K-gated. Left open **to Phase
35**: the P34-R2 liveness gate's held-open half — the live-binding
drain + fault-probe handoff (roadmap 35.3) — and the G-19-1 reclaim
thread's execution context.

**Phase 35 — the live-binding lifecycle phase (in flight —
milestone landed).** `PLAN-PHASE35.md` (rulings P35-R1..R5,
dispositions DQ-35-1..8 all (a)-ratified): the kernel quiesce of a
live `DmaDomain`, the held-binding drain, and the TCG re-provision
arc. Landed: `quiesce_domain_devices` + `drain_held_binding` (the
live arm — liveness pair → provability gate → `disarm_queue_for_bdf`
(the second `queue_armed` writer) → `revoke_domain_mappings` →
doorbell→bounded FSTS fault-probe → `drain_faults` →
`detach_and_deprogram` ALWAYS, `[P35-PROBE]`/`[P35-DRAIN]`/`[P35-QUIESCE]`
journaled) at 35.1; the door arms at 35.2 —
`SYS_DMA_DOMAIN_QUIESCE` on an attached domain runs the real §3.2
leg (`quiesce_attached_hardware_leg`, verdict recorded once in
`DmaDomainClaim.hardware_quiesce`), `claim_drain_entry` carries the
hardware quiesce at the door-boundary drain points (the
permanent-wedge arm closed; G-19-1's context question dispositioned
— the dedicated reclaim thread stays deferred per DQ-35-2(a)), and
the capless live held binding drains inside `SYS_DMA_ATTACH_DEVICE`.
**The milestone landed at 35.3** (TCG `ptvblk` + `intremap=1`, 3/3
deterministic, the DQ-35-4(a) revoke-and-re-claim choreo): gen-1
drives the PHASE4-held binding live → anchor-revoke → gen-2 re-claim
→ `[P35-DRAIN] bdf=0000:00:03.0 old_did=1 new_did=0 disarmed=true
revoked=1 probe=true` → `pt vblk attach=Ok` → `[P35-QUIESCE] did=2
cleared=1` → `pt vblk quiesce=Ok` → `pt vblk detach=Ok` → `pt vblk
gen2 quiesce=Ok`; refused paths (`intremap=0`, `pt`) stay
side-effect-free with zero P35 markers. 35.4 closed the
dispositions (n-34-2's posted-write window is the drain's
documented answer; the source-1 budget re-check drew zero new
draws); 35.5 records `kernel/logs/r35-k/NOTES.md` — every parked
leg carried + **35-K1**, the roadmap's own Phase-35 text
(35.1 fault matrix, 35.2 service withdrawal, 35.3 guest-side
re-serve, 35.5 teardown storms, 35.6 deferred teardown) verbatim and
K-gated, kernel prerequisites re-pointed at the landed mechanism —
plus the carries sweep + doc tails. R-LDD-8's "one LDD until
Phase 35 proves re-provision" got its H/T half recorded; the
across-LDD-death guest half stays K. Phase-36 direction per the
roadmap: interrupt door completion — `SYS_VCPU_KICK` (A-36-1),
MSI/MSI-X authoring + delivery, trigger/polarity, the async VMM
channel; the AMD nested-KVM box still gates every guest-observing
leg (DQ-29-1).

## Phase-35 close-out and Phase-36 direction (2026-09-22, PLAN-PHASE36 36.7 — status text only)

**Phase-35 closed complete at 35-rev** (the sign-off in
`PLAN-PHASE35.md`): the live-binding lifecycle arc landed —
disarm + fault-probe inside `SYS_DMA_ATTACH_DEVICE` (DQ-35-3(a), no
separate verb), the closing drain pass over `holds`, the
every-active-entry stamp cut, the `[P35-QUIESCE]`/`[P35-PROBE]`/
`[P35-DRAIN]` journal legs; `kernel/logs/r35-k/NOTES.md` carries the
parked guest legs and the promoted 32-K set verbatim. Residuals were
the n-35-1..3 records — re-dispositioned at 36.7 (n-35-1 → a 37.x
lane; n-35-2/n-35-3 recorded posture) — and the K/parked rows
unchanged.

**Phase-36 landed as the interrupt-door completion phase** —
the milestones the direction paragraph named:

- **The kick door** — `SYS_VCPU_KICK` (row 76, A-36-1): flag latch +
  resident-cpu IPI at `VCPU_KICK_IPI_VECTOR` (254) + entry/fold
  consume reporting `VCPU_RUN_EXIT_KICK` (16) — never a host-vector
  `ExternalInterrupt` (DQ-36-2(a)); "the current or next run
  observes the kick" (P36-R2).
- **The per-vector mint** — `SYS_INTERRUPT_MSI_BIND` (row 77,
  A-36-2): the claim-authorized lazy `Interrupt` singleton per
  MSI/MSI-X table index, kernel-authored remappable IRTEs over the
  `IrteBand` (kernel-owned index band above the direct-mapped sid
  ceiling, `SVT=ALL`/`SQ=FULL` on the real sid), the reserved IDT
  vector band (`MSI_VECTOR_BASE`=152, `COUNT`=16), `SYS_IRQ_ACK`'s
  MSI re-arm branch (edge semantics), and the `SYS_ERR_MSI_*` band
  `MAX-16..18`.
- **The guest-visible cap chain** — DQ-33-4's excision lifted at
  36.4: authored MSI(`0x05`)/MSI-X(`0x11`) caps served by the shadow
  (`MsiProgrammed`/`MsixMcForwarded` write policy), the real MSI-X
  table reachable through the claim's IoMem (PASSTHROUGH, P36-R3),
  and the bounded `SYS_DEVICE_CFG` extension arming Enable+Fmask —
  the arm reaches silicon verbatim (`readback=0x80018411`) while
  delivery stays the named K/HW leg on real silicon (36-K2).
- **INTx authoring** — A-36-3 (36.5): MADT ISO records →
  `Authored{gsi,trigger,polarity}` → the `Interrupt` cap's authored
  dword → `SYS_INTERRUPT_BIND` programs the authored RTE
  (`rte=authored(…)`, masked-on-bind preserved); n-32-1's
  masked-level/edge conventions got their authored bindings.
- **The claim-span contract class** — declared spans + resolve-time
  preflight (36.2), the mint surface's precondition (DQ-36-6).

`kernel/logs/r36-k/NOTES.md` is the verbatim K record (final form at
36.7); the amendments are ratified in `R0_E1`'s Phase-36 block; the
r36-7 sweep re-dispositioned every open carry. **Phase-37 direction:**
the exit's gated halves — MSI/MSI-X delivery on real silicon +
guest-observed kick ordering — are the named K legs (36-K1..36-K4);
`containment_confirmed` on real silicon; n-35-1's queue-index fix is
a 37.x lane; the roadmap's own Phase-37 agenda proceeds per the
carries table.

## Phase-36 close-out and Phase-37 direction (2026-09-22, PLAN-PHASE37 37.5 — status text only)

**Phase 36 — the interrupt-door completion phase: CLOSED.** The 36-rev
internal review returned REVISE and the 36.8 corrective discharged it
(the isr_253 EOI-only gate + the `MSI_BIND` dedupe recheck; sign-off in
`PLAN-PHASE36.md`). Delivered: `SYS_VCPU_KICK` (row 76, A-36-1) and
`SYS_INTERRUPT_MSI_BIND` (row 77, A-36-2) — the only ABI rows consumed —
the claim-span contract (36.2), the cfg-shadow un-excision + the
bounded `SYS_DEVICE_CFG` MSI-X message-control extension (36.4), the
INTx authored bindings (A-36-3, 36.5), and the m-35-1..3 dispositions
(36.6); MSI/MSI-X delivery on real silicon stays the named leg
(`r36-k` 36-K2, carried verbatim into `r37-k`). Host suite
2264→2272/0/19 across the phase.

**Phase 37 — the containment-verdict phase (in flight — the TCG
milestone landed).** `PLAN-PHASE37.md` (rulings P37-R1..R8;
dispositions DQ-37-1..6 all (a)-ratified): the roadmap's 37.3
fault-injection leg executed on the emulated VT-d backend — the
delivered-verdict journal (37.1, `[P37-FAULT]` chain); the TCG
milestone (37.2): queue armed at the unmapped IOVA `0x8400000` on the
live-attached domain → doorbell → FRCD → delivered →
`Quarantined` + `containment_confirmed` → `SYS_DMA_DOMAIN_GETFAULT`
typed record (`pt fault recorded reason=262 iova=0x8400000 id=25`) →
A-16-5 reclaim eligibility; the verdict-contract pins (37.3,
`r37_3` ×18); and the bare-metal AMD campaign recorded run-ready
verbatim — `kernel/logs/r37-hw/NOTES.md` (37-HW-1..37-HW-5) +
`kernel/logs/r37-k/NOTES.md` (the r36-k inventory promoted +
37-K1/37-K2) — parked per the row's own clause, never a claimed
result. **Zero ABI rows consumed** — DQ-37-2(a) GETFAULT-only:
A-37-1 `SYS_DMA_DOMAIN_SET_NOTIFY` stays named-not-consumed; rows
67–69 keep the `SYS_ERR_DMA_UNSUPPORTED` reserved arm and 78–79 stay
reserved. **Phase-38 direction:** per the roadmap row's own exit
clause ("parked, not skipped, and 38 proceeds on the emulated leg
only"), Phase 38 — GPU, display and input via the LDD — proceeds on
the emulated leg (38.1's QEMU virtio-gpu/virtio-input passthrough
leg); the 37-HW campaign stays run-ready until the AMD box exists.

## Phase-37 close-out and Phase-38 direction (2026-09-22, PLAN-PHASE38 38.7 — status text only)

**Phase 37 — the containment-verdict phase: CLOSED.** The 37-rev
internal review returned **SOUND** (0c/0M/1m/3n —
`REVIEW-INTERNAL-PHASE37-2026-09-19.md`, merge `d7f1e9fd`): the
emulated-VT-d milestone reproduced verbatim from the committed
evidence (`kernel/logs/r37-2/ptvblk-ir1/`), the verdict-contract
pins (`r37_3` ×18) and structural pins (`r37_5`/`r37_6`/`p37_rev`)
hold; the single minor (m-37-1) is prose-only — the designed §4.5
containment is stronger than the clause; n-37-1..3 recorded. The
bare-metal AMD campaign stays parked run-ready verbatim
(`r37-hw`/`r37-k`) per the roadmap row's own clause — user-owned
provisioning.

**Phase 38 — the LDD-display phase (in flight).** `PLAN-PHASE38.md`
(rulings P38-R1..R8; amendment **A-38-1** ratified — row-74 contract
text appended, zero ABI rows consumed; dispositions DQ-38-1..8 all
(a)-ratified). Landed at this tail: **38.1** the A-38-1 machinery —
chunk-granular IoMem claim mint (`ddenv::iomem_chunk_size_bits`
{12,21,30}; `MAX_CLAIM_IOMEM_MINTS=192`; DDENV v2 occupancy) + the
PS-bit leaf machinery (`arch/x86_64/svm.rs` landed; `vmx.rs`
compile-only twin) + the authored `0x30` ROM-BAR probe (enable bit
held clear); **38.2** the TCG ptgpu milestone — 7/7 cells green,
3-run determinism, both intremap postures: per-device chain
ddenv→cfg shadow (authored MSI-X `0x11` only, ROM row `rom=0x0`)→
barmirror chunk leaves (gpu bar1 `leaves=1`, bar4 `leaves=4`)→
dma domain→**attach refused `Door rc=0xfffffffffffffff8`**
(`VirtioDevice entry not found` — the broker handoff table carries
only boot_selftest's vblk; the kernel-side registration lanes are
the **38.2b attach-completion lane in flight**)→MSI-X via claimed
IoMem (gpu `vectors=3` bound+armed; inputs `vectors=2` refuse
`BandExhausted rc=…ee`)→teardown `steps=13`→gen-2 re-claim live;
**38.3** the contract pins (`r38_3` ×22); **38.4** the parked
campaign + K run-ready records (`r38-hw` 38-HW-1..4 / `r38-k`
inventory + 38-K-1..4); **38.6** the `tools/linux-guest/` Buildroot
recipe — image host-built to completion (bzImage sha256
`b04fa054…`, initramfs `2241508d…`, linux 7.1.13, real 12m53s) —
evidence-of-recipe only, the boot stays 38-K-2; **38.5** the
CRIT-DECAY (c) exception record — input/display never exported over
vsock, no native consumer, serial stays the native UI surface
(`ARCH-DECISION-3` R-LDD-6 bookkeeping tail). **Phase-39 direction:**
the relocation of the machine-specific Navi33 candidate-discovery
policy out of the kernel is Phase-39/R0.11 territory
(DQ-38-7(a)); the 37/38-HW campaigns stay run-ready until the AMD
box exists — P38-R6 never plans a run that takes the owner's
display.

## Phase-38 close-out and Phase-39 direction (2026-09-22, PLAN-PHASE39 39.7 — status text only)

**Phase 38 — the LDD-display phase: CLOSED.** The attach-completion
lane **38.2b landed** (`fe000f6e`, merged `150a230c`) — the broker
handoff table's virtio registration completed and the ptgpu chain's
attach path returned `attach=Ok` on the emulated backend; the
doc-tail/disposition lane **38.8 landed** (`0978ca22`); and the
**38-rev internal review returned SOUND** (`256bbef8` —
0c/0M/2m/2n). The bare-metal RX 7600 campaign stays parked
run-ready verbatim (`kernel/logs/r38-hw/NOTES.md` 38-HW-1..4,
`kernel/logs/r38-k/NOTES.md`) per the roadmap row's own clause —
user-owned provisioning, the owner's boot GPU untouched (P38-R6).

**Phase 39 — the R0.11 hardening / Ring-0 device-model removal
phase (in flight).** `PLAN-PHASE39.md`: **39.4** landed THE
REMOVAL — the Phase-7-era in-kernel device-model set
(`guest_control/` whole, the SVM/VMX smoke islands, the
launch/exit-emulation plumbing, `build.rs`, the
`guest-control`/`linux-guest-*`/`hypervisor-*-smoke` features) is
out of Ring 0; mechanism survives per P39-R2; the host suite
re-baselined 2536→2530 at `fc2da91` → 2565→2559 post-rebase,
every movement named in the delta table. **39.7** lands the
DQ-39-5(a) verdict: the machine-specific Navi33
candidate-discovery policy relocates out of
`kernel/src/pci/topology.rs` to `tools/navi33_candidates.py` — the
r38-hw bench campaign's GPU-selection step is its named consumer,
so relocation (not deletion) is the honest end; the kernel keeps
BDF enumeration + the claim surface only, and the IOMMU's
adjacent consumer surface (`gpu_candidates_blocked`, the
candidate block loop, the coverage log) left with the policy. The
37/38-HW campaigns stay run-ready until the AMD box exists —
parked, not skipped.

## Phase-39 close-out and Phase-40 direction (2026-09-22, PLAN-PHASE40 40.6 — status text only)

**Phase 39 — the R0.11 hardening / Ring-0 device-model removal
phase: recorded at branch state.** Landed on
`hoplite/parion-f1e092d0`: **39.4** THE REMOVAL (`b0379add`,
pins/delta `d57be88d`, docs `720ca229`) — the Phase-7-era
in-kernel device-model set out of Ring 0, mechanism surviving
per P39-R2; **39.5** the F-22 pair verdicts (`b448e2e0`) —
F-22-12 pinned host-structural, F-22-1 dispositioned at its
named owner (40.2's freeze venue); **39.6** the lifecycle
fault-injection campaign (`5e5446c4` + TCG `a85bdbbe`,
FINDING-39-6-1/2 live) and **39.6-corr** its corrective
(`0fb6ee84`); **39.7** the DQ-39-5(a) Navi33 relocation
(`2b3631bc`/`eca33dd9`). Still running under parallel lanes at
this branch: **39.8** (dispositions + hygiene) and **39-rev** —
recorded verbatim, never pre-staged (DQ-40-8(a)).

**Phase 40 — the R0.12 ABI and wire freeze phase: R0.12
CLOSED.** The milestone reads verbatim at the architect's 40.5
sign-off — freeze-effective commit `31dd2a84`: *ABI frozen with
a CI guard; wire contracts versioned and frozen.* The phase's
legs: **40.1** the machine-derived 0–79 census (74 implemented /
3 reserved-typed / 3 reserved-unknown / 0 dead / 2 orphans /
2 named-not-consumed); **40.2** `docs/ring0/ABI-FREEZE-1.0.md`
authored — the served set pinned verbatim, the amendment gate
stated, F-22-1 closed ratified-as-is; **40.3** F-22-9
discharged (74/74 wrapped, zero gaps); **40.4** the mechanical
guard — `tools/freeze_manifest.py` derives the frozen surface
into the committed `conformance/abi-freeze-1.0.manifest.txt`,
`tools/check-abi-freeze.sh` fails any drift without a §13-record
or `decisions/` amendment marker, `.github/workflows/abi-freeze.yml`
runs it in CI; **40.5** the architect's sign-off — R0.12 CLOSED,
outstanding items named to owners (F-40-1-5 → a 41.x corrective
row; F-40-3-1/3 → the amendment-or-fix lane); **40.6/40.7** this
tail + the dispositions sweep; **40-rev** the phase's exit gate,
running under its own lane. Post-freeze growth rides the
amendment gate only — additive minors inside negotiated windows,
or an explicitly negotiated new window — each change carrying
its companion amendment file; the row's blocker column
("Mudanças wire ad hoc") is the discipline this ends. **Next:
R0.13** — the multi-platform matrix; `PLAN-PHASE41.md` ratified
(`a541909a`), "no Tier 1 claim without both vendors on HW"
verbatim.
||||||| parent of 0f1edbf3 (phase39 39.8: the doc+structural half — DQ-39-9(a) re-point records appended verbatim at r37-k/r38-k END (6 moot / 11+12 re-pointed per inventory, every leg named at its surviving carrier); carries sweep — all 28 rows re-dispositioned at 39.8 + 8 phase-new rows (F-40-1-5→41.x, F-40-3-1/3→post-freeze amendment-or-fix lane, m-38-2→post-freeze DDENV-schema corrective, FINDING-39-6-1/2 closed 0fb6ee8, m-38-1 record-only); phase-close tails (RING0_ROADMAP close-out naming 39-rev + IOMMU/HYPERVISOR_STATE tails + TRACK-U discharge note); r39_8 x7 structural pins; r28-svc TCG evidence (attributed ARMED lines on the scripted leg); ledger row at END; sidecar r39-8-dispositions.cmd.txt)

## Phase-39 close-out (2026-09-22, PLAN-PHASE39 39.8 — status text only)

**Phase 39 — the R0.11 hardening / Ring-0 device-model removal
phase: all substantive rows landed; the exit gate is 39-rev.**
Every content row is recorded done in `PLAN-PHASE39.md`'s ledger:
39.1 (ddenv freeze-prep), 39.2 (audit brief), 39.3 (the fuzz
campaign), 39.4 THE REMOVAL, 39.5 (F-22-12 pinned host-structural +
F-22-1 dispositioned — closed at its named owner, 40.2's
ratified-as-is), 39.6 (the lifecycle fault-injection campaign),
39.6-corr (FINDING-39-6-1/2 closed at `0fb6ee8`), 39.7 (the Navi33
policy relocated to `tools/navi33_candidates.py` + the carries
sweep), and 39.8 (the final dispositions). **39.8 discharged the
phase's named carry**: `IPC_TIMEOUT_ARMED` now emits once per door
at the IPC door's own boundary carrying
`door=<name> ep=<cptr> domain=<vspace-root>` verbatim — TCG-proven
(`kernel/logs/r39-8/`); `is_address_in_usable_ram`'s unchecked add
landed `checked_add` (`1b09b7e1`); the orphaned linux-guest K legs
all re-pointed per DQ-39-9(a) verbatim; every open carry
re-dispositioned at its owner. **39-rev is the exit gate** — the
internal adversarial + fidelity review over the phase (the audit
HOLD stands verbatim at it: brief delivered, cycle pending).

## Phase-41 close-out (2026-09-22, PLAN-PHASE41 — status text only)

**Phase 41 — the R0.13 multiplatform matrix: CLOSED-with-named-carry
(architect sign-off, 41-rev SOUND 0c/0M/1m/3n).** The phase
published `docs/ring0/R0_13_PLATFORM_MATRIX.md` — 79 rows × 5
columns = 395 cells: 63 evidenced (all TCG-SVM, the one live
column), 282 gated ("not run — gated on X" verbatim, incl. the 15
KVM-Intel contract-parity cells), zero Tier 1 rows (the
HARDWARE_SUPPORT_POLICY Tier rows were written from the matrix
only — "no Tier 1 claim without both vendors on HW" held).
Deliverables: the 61-point cfg census + 18 PG rows (41.1); the
VMX→`VmExit` decode model — contract parity only, never execution
(41.2); the 6-cell TCG SVM regression grid, ptvblk-ir0
byte-identical to the r39-6-corr baseline (41.3); the two-vendor
silicon record — AMD's 42 legs verbatim re-pointed + Intel's
KI-1..7 authored run-ready (41.4); the matrix + Tier rows + the
DQ-41-3 discharge (41.5); dispositions + hygiene (41.6); the
inventory sweep (41-inv); and 41-corr's F-40-1-5 fix
(`VirtioDeviceEntry::clear_window_on_unmap` — exact-match
retirement on UNMAP success, manifest byte-identical). **The
carry:** the four silicon columns stay gated-named — user-owned
logistics (DQ-RM-6 verbatim); the 42.1 gate audit reads this
verdict's form, never a claimed parity. **Next: R0.14** — Kernel
1.0 readiness; `PLAN-PHASE42.md` ratified (`0131c32`).

## Phase-42 close-out (2026-09-23, PLAN-PHASE42 — status text only)

**Phase 42 — the R0.14 Kernel-1.0-readiness phase: CLOSED —
Kernel 1.0 readiness SIGNED OFF (architect sign-off on 42-rev
SOUND 0c/0M/2m/2n; P42-R8 / DQ-42-2).** The phase published the
readiness set: `R0_14_GATE_AUDIT.md` — all thirteen R0.x rows
re-derived machine-side (1 CLOSED-verbatim / 9 CLOSED-with-named-carry /
3 carried-into-1.x; 31 carries consolidated, every one with a named
owner; a carry without an owner is an audit finding, and none
exist) (42.1); `R0_14_TCB_STATEMENT.md` — the machine-derived TCB
(248 files / 140,584 LoC / 556 unsafe / 132 `asm!`), whitelist ×5
conformant (F-42-2-1's bounded-write leg amended in place) (42.2);
`tools/release.sh` + `MANIFEST.sha256` — 25 artefacts, input pins,
`--verify` byte-identical, two nondeterminism sources killed and
pinned (42.3); `R0_14_BOUNDARY_1.0.md` — the user-facing 1.0
contract: 6 supported-under-emulation / 15 gated-experimental /
6 refused, disjoint, evidence-only (42.4);
`R0_14_DIRECTION_1.X.md` — SharedFrame first §8 candidate,
multi-vCPU, audio, second LDD, Track G/U continuations (42.5);
all 27 plan carries + 11 newer re-dispositioned verbatim (42.6).
**42-rev SOUND** — all six verbatim axes PASS at `681237db`:
gate-audit re-derived independently (13 rows + 23 sub-rows,
30/30 roadmap cites, 75/75 evidence paths, ~80 SHAs);
`release.sh --verify` re-run on the lane's own second build —
**45m11s wall-clock, manifest byte-identical (25/25)**;
boundary fidelity 157/157 `path :: needle`, disjoint both
directions, carried ⊆ gated 31/31; literal roadmap exit
cell-by-cell clean; evasion hunt clean (no skipped row,
over-read, prose-pin, unverifiable cell, or leaked claim);
zero failed-to-reproduce. Findings dispositioned: F-42rev-1
(12 relayed anchors) + F-42rev-2 (`iommu/intel_vtd.rs` path)
re-aimed in place at sign-off; F-42rev-3/4 sanctioned
recorded-history per the drift convention. **The carry:** the
31 named carries ride verbatim — silicon columns user-owned
(DQ-RM-6), `vbridge`, TCG staging bound, ASCR residual,
stage_span headroom, m-38-2 → the 1.x DDENV amendment lane,
A-G1-1 wire armed-length → 1.x candidate. **Kernel 1.0** is
the annotated tag `r0_14-kernel-1.0` on this sign-off merge —
the tag is the exit's artifact; the roadmap itself stays the
living document. **Next: 1.x** — the direction note's venues.
