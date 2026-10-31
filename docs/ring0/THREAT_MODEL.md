# Ring 0 threat model
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Definir assets, adversários e fronteiras que o Ring 0 deve proteger.

## Estado e âmbito

**Scaffold documental.** Não há verificação formal nem equivalência a seL4. Abrange kernel, processos Ring 3, guests e devices; não afirma que propriedades já estão comprovadas.

## Assets e adversários

Assets: memória kernel, page tables, capability graph, scheduler/IPC, memória de processos e guests, EPT/NPT, tabelas IOMMU, estado device e registos privilegiados.

Adversários potenciais: processo/driver/VMM Ring 3, Linux guest e aplicações guest, device DMA, ACPI/PCIe malformado, syscall/mensagem IPC malformada, interrupção adversarial, guest state inválido e CPU com errata.

## Trust boundaries

| Fronteira | Mecanismo atual | Evidência | Lacuna |
| --- | --- | --- | --- |
| Ring 3 → syscall | CPtr/usercopy | `kernel/src/syscall/mod.rs:24-3052` | auditoria adversarial |
| Processo → IPC | endpoint/capability | `ipc/endpoint.rs:248-302` | timeouts e PI |
| Capability → object | CSpace/CDT | `cap/space.rs:758-885` | destruction/lifecycle |
| Driver → MMIO/DMA | broker authority + generation-checked domain lifecycle + transactional map/unmap + confirmed per-unit IOTLB invalidation | `kernel/src/platform/broker/authority.rs`, `kernel/src/iommu/domain.rs`, `kernel/src/iommu/table.rs`, `kernel/src/iommu/invalidation.rs`, `kernel/src/virtio/handoff.rs` | AMD device attach unsupported; no physical multi-IOMMU validation |
| Guest → VM-exit | handlers VMX/SVM | `vmx.rs:2881`, `svm.rs:2649` | ABI Ring 3 |
| Firmware → ACPI | checksum/parse | `acpi/mod.rs:45-140` | MADT/FADT/HPET |
| AP → estado partilhado | atomics/mutex/IPI | `smp.rs:250-347` | topologia/stress |

## Propriedades pretendidas

Integridade, isolamento, não escalada de autoridade, revogação, cleanup, deny-by-default e contenção de falhas. DMA não pode atingir memória fora do domínio; guest não pode atingir memória host.

## R0.1B capability and IPC evidence

The CSpace/CDT host harness exercises production `space.rs`, `cnode.rs`, and
`cdt.rs` operations for CPtr resolution, copy/mint/move authorization, slot
reuse, revoke, and transactional IPC deposits. It proves finite module
behaviour only: the host replaces the freestanding registry and mutex boundary.
The CNode dispatcher path (`current_cspace_root` and frame decoding) and the
registry-backed endpoint/notification cleanup have also run in temporary-
artifact QEMU. Usercopy-backed cap transfer and live SMP races remain separate
runtime-integration work.

CPtr is a caller-Cspace slot address, not object identity. Authorized slot
replacement does not itself create authority; pending IPC snapshots the
resolved capability and rejects a revoked source before commit. See
`KERNEL_INVARIANTS.md` and `decisions/ADR-0001-CPTR-IDENTITY-AND-SLOT-REUSE.md`.

## R0.1B.3 runtime boundary update

Temporary-artifact QEMU now covers the Ring 3 syscall boundary for a bounded
IPC matrix: usercopy rejection, CSpace-local capability resolution, transactional
deposit rollback, and the rule that a receiver is runnable only after a complete
`pending_ipc` result is installed. The trace is feature-gated and records the
matched TCB, endpoint queues, pending state, and copyout phases. It does not
cover adversarial SMP wakeup races, timeout/priority inheritance, or a general
copyout-after-commit recovery policy.

A failed queued-send transfer is fail-closed: receiver-side rejection sets a
one-shot sender error completion and wakes that sender, rather than requeueing
it for an ambiguous later success.

## R0.1C.2 SMP ownership update (2026-07-13)

The live fixture uses only loader-registered Ring 3 TCBs. Deferred
self-migration prevents a running source context from acquiring a second
placement. Destination acceptance and timeout rollback serialize on the TCB
lock, so delayed delivery cannot race into a second runnable placement. The
missing-acceptance fault point is feature-only and exposes neither production
control nor new authority. Coverage remains finite: arbitrary saturation,
priority inheritance, and topology beyond the four fixed queues are not
security claims.

## R0.1D TLB revocation boundary (bounded contract complete)

A stale translation can turn a freed physical frame or page-table entry into a
cross-address-space integrity failure. R0.1D serializes requests and requires
every fixed online CPU to acknowledge local invalidation before VMM unmap
callers receive a frame to reclaim. The policy is conservatively broadcast
because active-vspace bookkeeping is not a linearizable CR3-transition record.
A missing ACK is terminal. Three isolated four-vCPU fixtures and a terminal
withheld-ACK fixture cover this bounded implementation; table destruction, CPU
hotplug and PCID/INVPCID are not covered claims.

## R0.1E boot-stabilization boundary (2026-07-15)

The old `0x7005` failure was kernel-stack underflow, not a low user mapping;
mapping low memory or relaxing U/S or NX would have weakened isolation without
addressing it. The feature-gated fault snapshot uses only try-locks, reporting
sentinels rather than waiting on a scheduler or TCB lock in an exception path.

The TLB target is now the active/pending CR3 union. A CPU transitioning to the
edited CR3 cannot be omitted, while a CPU executing an unrelated VSpace need
not receive a vector it cannot service with IF masked. This remains a bounded
four-CPU, non-PCID contract; hotplug and general TLB concurrency are excluded.

## R0.1C SMP handoff boundary (in progress)

An AP receiving a runnable-thread handoff is an authority and availability
boundary: a failed bounded-mailbox enqueue or TCB contention must not erase the
only runnable placement or create one on two CPUs. Scheduler handoff now treats
mailbox refusal as a source-retention result and drains mailbox entries with the
normal TCB lock. The current evidence is a finite host regression plus a
temporary `-smp 4` boot that reached all AP scheduler loops. It does not cover
adversarial mailbox saturation, simultaneous wakeup and migration, or priority
inheritance; those remain R0.1C exit work.

The first raw saturation attempt is explicitly unsafe as a test mechanism: it
caused a temporary-QEMU `#UD` in a debug copy precondition before any R0.1C
marker. No production feature remains enabled for it. Treat the bounded MPMC
mailbox's duplicate-token and contention contract as unverified until a safe
harness establishes it; do not infer that queue failure is harmless.

## R0.2A MADT firmware-input boundary

MADT record lengths, counts, checksums, APIC IDs, firmware UIDs and interrupt
overrides are firmware-controlled input. The R0.2A parser fails closed for
malformed or conflicting known records, bounds all retained records, and makes
no privileged hardware change from parser output. A parsed topology is not
authority to start an AP, reprogram an interrupt controller, or enable x2APIC.

R0.2A.1 treats a pre-barrier mask as incomplete state rather than a failed AP.
Only a bounded post-barrier mismatch is unsafe. Logical CPU masks are derived
through an explicit APIC-ID mapping, preventing a firmware APIC ID from being
used directly as a bit position.

## R0.2B planned AP-bootstrap boundary

MADT is firmware-controlled input, so an enabled processor record is not
authority to index a kernel array, write an ICR, or reuse the trampoline. The
planned xAPIC-only profile freezes a four-entry identity map: logical IDs are
the only scheduler/TLB/stack indices, while APIC IDs are used only at the
validated IPI boundary. Type-9/x2APIC and IDs above 255 are observed but
excluded; no truncation is allowed.

An AP which receives INIT/SIPI but does not acknowledge matching identity and
epoch could start late and access shared bootstrap resources. The planned 1.0
policy is therefore terminal after any selected-AP IPI failure, never degraded
continuation or reuse. Before an IPI, invalid/absent MADT safely selects
BSP-only. R0.2B must retain R0.1D's rule that only confirmed online logical
CPUs participate in TLB target/ACK masks; IOAPIC routing and interrupt
affinity remain a separate R0.2C attack surface.

## R0.2B-T model boundary

The R0.2B-T model turns firmware identity and bootstrap acknowledgement into
checked data before any future hardware operation: APIC values remain `u32`,
logical IDs are the sole mask/resource keys, and stale or duplicated
identity/epoch acknowledgements fail closed. A pre-INIT failure may select
BSP-only; post-INIT timeout is terminal and locks the slot/resources against
reuse. Host tests prove only this deterministic policy model, not the runtime
atomic implementation, timer source, AP delivery or routing.

## R0.2B-I.1 runtime identity boundary

The R0.2B-I.1 integration freezes the selected topology before SMP startup and
uses `LogicalCpuId` for every array, mask and scheduler/TLB target. Raw APIC
identity is resolved only for the xAPIC ICR destination or for diagnostics.
The legacy INIT/SIPI path remains fixed and is admitted only for its dense
compatible subset; a missing, sparse or otherwise incompatible map remains
BSP-only rather than converting firmware input into a hardware destination.

## R0.2B-I.2 bootstrap-slot boundary

A late or misidentified AP must not consume a slot prepared for another AP.
The I.2 slot therefore carries independent topology/attempt epochs and validates
full-width addresses and identity before online state. The only raw trampoline
pointer is confined to the BSP/AP boundary and is guarded by a stable layout.

## R0.2B-I.3A deadline boundary

CPUID timing leaves are capability input, not an assumption. A missing
invariant-TSC bit, zero/overflowing divisor or frequency, or disagreeing 0x15
and 0x16 values cannot start an AP. After INIT, a late AP yields terminal
quarantine rather than a retry or silent continuation. Ordered BSP reads give
local deadline ordering only; they do not claim cross-core TSC synchronization.

## R0.2B-I.LC selected-target boundary

An A.1-only build must not INIT/SIPI a logical CPU that firmware did not place
in the selected mask. Target authority is the published A.1 snapshot, not a
literal four-CPU range and not a population-count iteration. Unselected
logicals never receive payload preparation or IPIs; a missing/inconsistent
snapshot remains BSP-only before any AP attempt.

## Phase 7 verified boundaries (2026-09-05)

The following boundaries were verified during Phase 7 and are recorded as
fail-closed evidence. They do not close the gaps listed below.

| Boundary | What was verified | Evidence | Remaining gap |
|---|---|---|---|
| A1 VSpace teardown | `destroy_vspace` walks PML4, returns leaf+table pages, telemetry skips active/affinity guards | `kernel/logs/solo-integration/teardown-a1a2.cmd.txt` | PCID/INVPCID, hotplug, general table destruction |
| A2 CSpace teardown | `destroy_cspace` walks CNode tree, revokes per cap, returns unreferenced objects with exact physical discipline | `kernel/logs/solo-integration/teardown-a1a2.cmd.txt` | arbitrary CSpace nesting stress |
| A3 process exit | `SYS_PROCESS_EXIT=49` suspends threads, destroys CSpace then VSpace, reaper sweep handles interleaving | `kernel/logs/solo-integration/process-exit-a3.cmd.txt` | none recorded for this bounded path |
| C1 IPC timeouts | all 15 blocking-IPC sites accept a deadline and wake with typed `SYS_ERR_IPC_TIMEOUT` | `kernel/logs/solo-integration/ipc-timeouts-c1c3.cmd.txt` | priority inheritance (C2) remains design-only |
| C3 copyout contract | after a committed capability deposit, a failed receiver copyout returns `SYS_ERR_IPC_COPYOUT`; deposited caps remain | `kernel/logs/solo-integration/ipc-timeouts-c1c3.cmd.txt` | sender-context copyout paths still log-and-lose |
| D1 storage path | real virtio-blk read through fixed DMA window, split-ring, read-only fixed-layout VFS, exact file content match | `kernel/logs/solo-integration/storage-d1.cmd.txt` | write path, multi-sector streaming, separate VFS server deferred to D2+ |

## Phase 7.7 DMA lifecycle hardening (2026-10-23)

The DMA boundary was hardened and exercised against the production modules.
This section records bounded evidence, not a physical-isolation claim.

| Property | Implemented/verified | Evidence | Residual |
|---|---|---|---|
| Empty/invalid DMA permissions | `authorize` rejects zero permissions; `add_range`/map reject empty and write-only requests | `aud050-repro-pre-fix.cmd.txt`, `aud050-post-fix.cmd.txt`, `phase3_tests::authority`, `dma_domain_tests` | none for the authority surface |
| Grant/device ownership | Broker binds a device location; attach and registration reject another BDF; second authority bind rejected | `dma_domain_tests`, `virtio_tests::handoff` | kernel-internal caller is trusted |
| Lifecycle linearization | `Revoked` blocks map/authorize; generation-checked handle rejects stale IDs after slot reuse | `DMA_LIFECYCLE_CONTRACT.md`, `dma_domain_tests` | no formal proof |
| Transactional mappings | Preflight bounds/alignment/overlap/alias/capacity; rollback on allocation, write and read-back failure; unmap restores on write failure | `dma_table_tests` | bounded to 64 pages/operation |
| Multi-unit invalidation | Explicit inventory; all enabled units visited; per-unit completion; partial never global success | `dma_invalidation_tests`, `dma_hardening_tests` | host boundary only for >1 unit |
| Intel protocol | Context + IOTLB completion polls per unit | QEMU D1 and G3 logs | single QEMU unit, TCG |
| AMD protocol | Dedicated completion store, monotonic sequence, ring wrap, all units visited | host dispatch/completion tests | no AMD hardware; device attach unsupported |
| Revocation order | Linearization -> quiesce -> unmap -> context clear -> confirmed flush -> release/quarantine | G3 revocation log, `virtio_tests::handoff` | caller must provide quiesce |
| Quarantine | Failed teardown retains tables/handles; explicit recovery only | handoff quarantine test, counters | user-page retention across process exit is A1/A3 work |
| Diagnostics | Bounded counters for domains/mappings/flushes/timeouts/quarantine | `IommuManager::snapshot`, `summary_log` | no unlimited logging |

**Closed by this work:** AUD-050 (zero-permission authority) and AUD-047
(AMD multi-unit early return). Both have pre-fix reproductions and post-fix
tests; no physical multi-AMD evidence is claimed.

**Explicit non-claims:** no passthrough, no new IOMMU activation mode, no AMD
authorized device attach, no interrupt remapping, no ATS/PRI, no nested
translation, no physical multi-IOMMU isolation. QEMU is one Intel unit under
TCG; the G3/D1 runs used a reduced initramfs because this environment's
unrelated LLM/vision agent loading exhausts its fixed untyped pool (the base
commit fails the same way).

## Known-open gaps (do not claim closed)

- **C2 priority inheritance:** design-only, not ratified or implemented.
- **AUD-055 context-switch window:** old side marks Ready before `switch_to` saves context; a racing `TCB_DELETE` can free the slot mid-save. Fix belongs to a scheduler-focused step.
- **AMD device context:** authorized AMD domains cannot attach a device; devices remain behind the blocked DTE. No AMD runtime isolation claim.
- **Physical multi-IOMMU:** host tests cover 1/2/4/7 units, but no QEMU or physical multi-unit run exists.
- **Quarantine page retention across process exit:** IOMMU tables/identifiers are retained, but the A1/A3 teardown integration for user pages is separate work.
- **Interrupt remapping / ATS / PRI / nested translation / passthrough:** unsupported.
- **I.3B multi-AP runtime:** E1 re-review on the R2 baseline returned `HOLD`; multi-AP KVM evidence is host-gated.

## Limitações, decisões pendentes e atualização

Faltam ownership de device, interrupt remapping, lifecycle vCPU e fault injection. Atualizar antes de cada capability privilegiada, device model ou alteração ABI.
