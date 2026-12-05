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
| Driver → MMIO/DMA | proposta: `DmaDomain` cap (A16-D-1) | `iommu/mod.rs:251-289`; `R0_6_IOMMU_DESIGN.md` §2, §6 | veja R0.6 DMA attack-surface abaixo; F-15-x dispostos no design doc; ainda UNRATIFIED |
| Guest → VM-exit | handlers VMX/SVM | `vmx.rs:2881`, `svm.rs:2649` | ABI Ring 3 |
| Firmware → ACPI | checksum/parse | `acpi/mod.rs:45-140` | MADT/FADT/HPET |
| AP → estado partilhado | atomics/mutex/IPI | `smp.rs:250-347` | topologia/stress |

## Superfície de ataque DMA (R0.6 audit — Phase 15)

> **Fonte:** audit `docs/ring0/R0_6_AMDV_I_AUDIT.md` (F-15-x).  Esta fase é
> *apenas documental*; não ativou `iommu-program`, não programou tradução, e
> não alterou o comportamento de runtime.

### Agentes de ameaça

- **Device malicioso ou buggy:** um endpoint PCI (real ou emulado) com acesso
  mestre ao bus pode emitir DMA fora da janela autorizada, escavar
  page-tables do IOMMU, ou fazer overflow do command-/event-buffer.  O modelo
  atual depende de uma DTE de *fault*; sem handler, o fault é só um log
  (`kernel/src/iommu/fault.rs:1-32`).
- **Driver Ring-3 comprometido:** um VMM ou driver que segure um
  `CapType::VirtioDevice` pode pedir `map`/`unmap` em IOVAs que não mapeiam
  para `Frame`s que detém.  O broker `DmaDomainAuthority` já faz o gate por
  range, mas ainda não existe um `DmaDomain` cap nem syscalls públicos.
- **Firmware/ACPI malformado:** tabelas DMAR/IVRS podem omitir scopes ou
  inventar unidades; `platform/iommu_wiring.rs:121-128` falha fechado
  (`DeviceProtection::Blocked`), mas unidades adicionais descartadas pela
  redução `materialize_iommu_units` podem deixar dispositivos sem cobertura.

### Vetores e estouros

1. **DMA fora de domínio.**  Sem a programação por-dispositivo da DTE
   (`kernel/src/iommu/mod.rs:879-887` devolve `Ok(())` para AMD), um
   dispositivo atribuído a um domínio de convidado pode continuar a apontar
   para a tabela de bloqueio global, ou — pior — a DTE antiga pode continuar
   válida durante uma re-atribuição (`F-15-2`, `F-15-3`).
2. **IOMMU fault storm.**  Um dispositivo em loop com IOVA inválida gera
   eventos/faults repetidos.  Sem drenagem nem budget, o log/console pode
   saturar e mascarar um fault inicial.  O path atual não acelera, não para
   o dispositivo, e não notifica o dono (`F-15-8`, `F-15-11`).
3. **Confusão entre remapeamento de DMA e de interrupções.**  A backend
   `program_blocked_unit` ativa a tradução de DMA (`IommuEn` / `GCMD.TE`), mas
   não ativa o interrupt remapping (`IntRemapEn` / `GCMD.IRE`) e não o verifica
   em `ECAP` (`F-15-9`).  MSI/MSI-X pode então circular com endereços de bus
   não traduzidos, contornando o IOMMU para entrega de interrupções.
4. **Risco de quarentena e propriedade.**  `assign_device` sobrescreve o
   registo de atribuição em memória, mas não limpa o contexto/root/DTE
   anterior (`F-15-3`).  Não existe estado `Quarantined` nem rotina de
   `reset`/`recover` do dispositivo (`F-15-10`, `F-15-11`).

### Fronteiras de confiança afetadas

| Fronteira | Mecanismo atual | Lacuna |
|---|---|---|
| Dispositivo → IOMMU | DTE bloqueada na boot (AMD/Intel) | Sem DTE por dispositivo para domínios convidado; ver F-15-2. |
| Device → DMA | `DmaDomainAuthority` do broker | Sem cap `DmaDomain`; ver F-15-1, F-15-6. |
| IOMMU → kernel | `fault.rs` log | Sem handler; ver F-15-8, F-15-11. |
| IOMMU → interrupções | Sem IR modelado | Sem `IntRemapEn` / `GCMD.IRE`; ver F-15-9. |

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

## Phase 8 verified boundaries (2026-09-06)

| Boundary | What was verified | Evidence | Remaining gap |
|---|---|---|---|
| B1 AUD-050 zero-permission DMA | `authorize` rejects `DmaPermissions::PROHIBITED` with `PermissionDenied` before the range walk (empty set was a subset of every grant, reachable from ring 3 via raw DMA-map bits); regression covers Pinned and Bounce | `kernel/logs/solo-integration/b1-aud050-zeroperm.cmd.txt` | none on this surface |
| B2 AUD-047 multi-unit IOTLB | `amd_vi::flush_domain` invalidates every AMD unit; per-unit poll exhaustion fails closed with `HardwareTimeout`; `Ok` only after all units (mirrors `intel_vtd`) | `kernel/logs/solo-integration/b2-aud047-amd-multiunit-flush.cmd.txt` | multi-unit runtime is host-gated (QEMU exposes one IVHD) |
| A1 AUD-055 switch-out window | `switch_out_pending: Option<u8>` set at `do_switch_inner`'s choke point (same critical section as the `q.current` move), cleared only by the owning cpu after its `switch_to`; `delete_thread` fails closed on flag-or-current and undoes the dying mark on refusal (ADR-0007); bringup self-test regression | `kernel/logs/solo-integration/a1-aud055-switchout-window.cmd.txt` | multi-AP runtime race exercise is KVM-host-gated |
| F1 slot layout single-source | bootstrap root + child CSpace slot contracts live in `veridian-shared::slot_layout` with an in-module policy note; kernel ROOT_*/init CPTR_*/libveridian CHILD_CSPACE_* all bound to it; values frozen | `kernel/logs/solo-integration/c1-f1-slotlayout-shared.cmd.txt` | init-private test slots intentionally not shared (not cross-crate ABI) |
| F2 explicit agent kind | loader takes `AgentKind`; no implicit kind test survives (safetensors-presence, `is_registry`, `agent_idx` math all gone as discriminators); audit rg zero matches | `kernel/logs/solo-integration/c2-f2-agent-kind.cmd.txt` | none recorded |
| E3 hypervisor descriptor audit | VMX/SVM launch+configure+exit state audited: zero fail-closed violations; five findings recorded (see HYPERVISOR_STATE.md E3 section) | `kernel/logs/solo-integration/c3-e3-hypervisor-descriptor-audit.cmd.txt` | findings F-E3-1..F-E3-5 recorded below |

## Phase 9 verified boundaries (2026-09-06)

| Boundary | What was verified | Evidence | Remaining gap |
|---|---|---|---|
| C3 sender-context typed error (9.1) | both vspace copyout failure sites write only `rax = SYS_ERR_IPC_COPYOUT` into the woken frame — no success shape over an unwritten buffer; caps remain | `kernel/logs/solo-integration/a1-c3-sender-copyout.cmd.txt` | — |
| Arch CALL fastpath out-struct gap (9.2, found by fixture) | the fastpath no longer serves out-ptr REPLY_RECV receivers register-only — `r14 != 0` falls to the slowpath (copyout + typed error); REPLY_RECV no-pending wake returns the frame result instead of a generic MAX | `kernel/logs/solo-integration/a2-ipc-copyout-fixture.cmd.txt` | the REPLY fastpath's `let _ =` copyout error-swallow (recorded below) |
| ipc_copyout pinned fixture (9.2) | two-thread ring-3 component proves the typed wake at boot (`[IC] sender-context copyout: PASS`) + reply-chain survival; host twin is the permanent `pinned_ipc_copyout_payload_resolves_end_to_end` regression | `kernel/logs/solo-integration/a2-ipc-copyout-fixture.cmd.txt` | — |
| VMX launch hardening (9.3) | F-E3-1 (host TR = launching core's TSS) and F-E3-2 (launches pinned under without_interrupts; IA32_KERNEL_GS_BASE saved/restored across the cycle) closed; RFLAGS-beyond-IF documented caller-clobbered | `kernel/logs/solo-integration/b1-vmx-launch-hardening.cmd.txt` | VT-x runtime + AP exercise host-gated |
| D2 write-in-place (9.4) | writable-mask contract (superblock offset 12), bounded write-in-place (handle-first, NoSpace beyond fixed len, sector-granular RMW), real virtio-blk type-1 WRITEs; VFS suite 1182/0 | `kernel/logs/solo-integration/c1-d2-write-path.cmd.txt` | runtime `[D2] write+readback: PASS` marker host-gated (sandbox QEMU 8.2.2 lacks VT-d level-4; control-proven pre-existing) |

## Phase 10 verified boundaries (2026-09-07)

| Boundary | What was verified | Evidence | Remaining gap |
|---|---|---|---|
| Reply-fastpath copyout totality (10.1) | both arch fastpaths are copyout-free by construction — the REPLY arm gates `frame.r14 != 0` (server receive out-struct) and non-CALL out-ptr reply clients to the complete slowpath; the `let _ =` swallow is deleted; the shared C3 policy note covers it | `kernel/logs/solo-integration/a1-reply-fastpath.cmd.txt` | — |
| Slowpath reply-chain pairing (10.1, review-by-boot) | all seven delivery sites pair BOTH reply-chain links (the arch fastpath's contract) — a slowpath REPLY_RECV's T4c.3 revalidation can now validate any CALL client; found because gate (a) routed the registry (an r14-server) to the slowpath for the first time | `kernel/logs/solo-integration/a1-reply-fastpath.cmd.txt` | — |
| libveridian R15 discipline (10.1, review-by-boot) | all five IPC wrappers pass `in("r15") 0u64` (block forever) — no libveridian call arms a C1 deadline from stale user r15 | `kernel/logs/solo-integration/a1-reply-fastpath.cmd.txt` | — |
| SYS_SEND wake honors the frame (10.2, review-by-boot) | the `SendResult::Blocked` wake pre-writes the default result (0 = delivered) and returns the frame-completed value on wake — a reply delivered to a chained reply-blocked sender is observed, never discarded (the 9.2 #3 class, closed on the send arm) | `kernel/logs/solo-integration/a2-ipc-copyout-reply-fixture.cmd.txt` | — |
| ipc_copyout reply-side fixture (10.2) | three-thread ring-3 component proves BOTH gates at boot: the chained-arm reply-blocked sender wakes with the typed `SYS_ERR_IPC_COPYOUT` (`[IC] reply-context copyout PASS`), and the server's real receive out-struct is verified written (`[IC] server recv out-struct written: PASS`); new pin 92f943eb…; the 9.2 arm unchanged-green | `kernel/logs/solo-integration/a2-ipc-copyout-reply-fixture.cmd.txt` | — |
| C2 ratification (10.3) | the design doc is RATIFIED-AMENDED with a committed Ratification Record — donation core first under `pi-inheritance` (every FIFO-order fixture passing unchanged), the D5 delivery-order change under its own `pi-inheritance-order` gate with a dedicated ordering fixture, D6 confirmed (priority-only; the SchedContext stays the CPU-time authority); implementation = the phase-11 contract | `docs/ring0/C2_PRIORITY_INHERITANCE_DESIGN.md` | implementation is phase 11 (feature-gated; zero default symbols until enablement is its own ratified step) |
| D3a multi-sector streaming (10.5) | g3 wire change (DATA_LEN_MAX=2048, OFF_STATUS 0xB00, D3_MAX_SECTORS=4, policy-noted); the transport's range closures batch reads (≤4 sectors per accessor call) and RMW only at write-span boundaries; the driver submits ONE virtio-blk request per range (per-request data-desc length, used-len count·512+1); VFS suite 1186/0 (1182 existing with zero fallout + 4 streaming tests) | `kernel/logs/solo-integration/c2-d3a-multisector-streaming.cmd.txt` | runtime `[D3] multisector stream: PASS bytes=768 ops=1` host-gated (the VT-d disposition) |
| D3b separate VFS server (10.6) | the driver becomes the `blk` provider (a server thread, pure RECV+SEND chunk protocol — no reply-chain machinery, no deadlock window) and the evidence client; the new `vfs_server` agent mounts the FS THROUGH the provider and serves `vfs` over existing IPC (HELLO cap back-channel, 48-byte chunks, userland-only); the authority split holds (the driver alone holds the DMA grant) | `kernel/logs/solo-integration/c3-d3b-vfs-server.cmd.txt` | runtime `[D3] vfs server: mount ok` / `[D3] client read via server: PASS` host-gated; single-client/single-requester discipline recorded |

## Phase 11 verified boundaries (2026-09-07)

| Boundary | What was verified | Evidence | Remaining gap |
|---|---|---|---|
| C2 PI donation core (11.1, `pi-inheritance` gate) | donation bookkeeping/publish/propagation land feature-gated — Tcb donation state, effective-priority placement, all closed-D3 hook sites; budget model untouched (D6: the SchedContext stays the CPU-time authority) | `kernel/logs/solo-integration/11.1-a1-pi-donation-core.cmd.txt` | enablement of either gate into the default profile is a separate ratified step — NOT done |
| C2 PI donation-core self-tests (11.2) | all six `[PI]` markers PASS in one TCG boot — establish, remove-on-delivery, chain bound at hop 4, timeout purge, exit purge, migration DEST_INSERT by effective priority | `kernel/logs/solo-integration/11.2-a2-pi-bringup-tests.cmd.txt` | KVM/multi-AP exercise is host-gated |
| C2 PI delivery order (11.3, `pi-inheritance-order` gate) | delivery selects the highest-effective-priority live waiter (FIFO tie-break); queues stay FIFO-linked; donation edge keeps FIFO-head semantics; `[PIO]` fixtures PASS; donation-only/default profiles unchanged (`.text` zero-delta) | `kernel/logs/solo-integration/11.3-b1-pi-delivery-order.cmd.txt` | enablement gated as above |
| Registry reply-failure hardening (11.4, C1) | a real mid-call client death (managed client timing out in reply-wait under a priority-starved server) produces `u64::MAX` from SYS_REPLY_RECV; the hardened loop logs it, re-arms its receive, and a post-death lookup is still served — `[REG] reply-failure tolerated: PASS` | `kernel/logs/solo-integration/11.4-c1-registry-reply-failure.cmd.txt` | — |
| F-E3-3/4/5 dispositions + R0.2B-I.3A-R2 close-out (11.5, doc-only) | entry-state harmonization vs backend-private recorded in the (still UNRATIFIED) R0.5 ABI doc; launch-time host-state revalidation contract for `Vcpu::run` written; R0.2B-I.3A-R2 verdict CLOSED against FINAL_AUDIT.txt's 13 criteria | `kernel/logs/solo-integration/11.5-c2-doc-closeouts.cmd.txt` | smp=1 BspOnly and r01c2 documented-blocked remain named external classifications |

## Phase 12 verified boundaries (2026-09-08)

| Boundary | What was verified | Evidence | Remaining gap |
|---|---|---|---|
| Retype `free=0` flood classification (12.1, A1) | the 8,241-line boot-log flood classified (a) — expected untyped exhaustion + an over-chatty userland retry loop, NOT a kernel accounting defect (watermark accounting exact: each exhausted 4 MiB source served exactly 1,024 pages, id7 never exhausted); fix: monotone `AGENT_MEM_NEXT_SRC` cursor in init's `provision_zeroed_region` stops re-probing dead sources; kernel untouched, each first failure still logged once | `kernel/logs/solo-integration/12.1-a1-retype-flood-rootcause.cmd.txt` | TCG flood 8,241→5 lines; spawn latency improved; no behavioral change to accounting |
| R0.5 backend mapping audit (12.2, B1) | every `?`-row of R0_5 §2/§3.1/§4/§5/§5.2 resolved against vmx.rs/svm.rs + SDM/APM/KVM; corrections in place (incl. a systematic decimal-as-hex error on unused VMX reasons and wrong SVM exitcodes); SVM intercept bits verified CORRECT vs the APM flat intercept index; audit appendix §8 with per-row verdicts + findings F-12-1..F-12-5 (incl. no `EFER.SVME` restore on SVM teardown) | `kernel/logs/solo-integration/12.2-b1-r05-backend-mapping-audit.cmd.txt` | SVM-side verification is code-level only — host-gated (no AMD SVM in this environment) |
| `VmExit` coverage + decode proof (12.3, B2) | every smoke-path exit both backends emit maps to a unified `VmExit` variant (coverage table R0_5 §8.3); decode skeleton `r05_vmexit_decode.rs` is a pure decode-model over the captured field layout (backend record types not host-reachable — honest form); 6 host tests, r01a 944/0/19 | `kernel/logs/solo-integration/12.3-b2-vmexit-coverage-decode-skeleton.cmd.txt` | `SVM_EXIT_INVALID` is a `run()` error outside the taxonomy (named); 7 taxonomy variants never emitted on smoke |
| Capability-rights policy + teardown audit (12.4, B3) | doc-only rights model for `Vm`/`Vcpu`/`GuestMemory` in `shared/src/r05_vm_policy.rs` (existing CapRights vocabulary, ADR-0005 creation discipline); §8.4 composition audit of the §1.5 vCPUs→VM→memory law vs `destroy_cspace`/`SYS_PROCESS_EXIT`/`PENDING_EXIT_VSPACES` with named gaps G-B3-1..G-B3-5 | `kernel/logs/solo-integration/12.4-b3-cap-rights-policy-teardown-audit.cmd.txt` | the ordering law is NOT merged (implementation is post-ratification); gaps named, not fixed |
| ADR-0010 word-parity artifact (12.5, C1) | the R0.1B.3 CALL/REPLY_RECV asymmetry fully sourced (REPLY_RECV's R8=window consumed the extra_ptr register — the register budget is exhausted); candidate shapes A1/A2/A3 vs freeze-B with pre-R0.12 compatibility cost + ratification checklist; lands UNRATIFIED | `docs/ring0/decisions/ADR-0010-CALL-REPLYRECV-WORD-PARITY.md` | verdict is the architect's |
| D3 multi-client/zero-copy disposition (12.6, C2) | ADR-0009 open question DISPOSTO: explicit deferral with three named entry criteria + a bounded future-shape sketch (sender_tid requester table; vision/llm granted-frame bulk channel); no syscall pre-authorized | `kernel/logs/solo-integration/12.6-c2-d3-multiclient-zerocopy-disposition.cmd.txt` | reopening requires a new ADR |

## Phase 13 verified boundaries (2026-09-08)

| Boundary | What was verified | Evidence | Remaining gap |
|---|---|---|---|
| Teardown protocol part 1 — in-CSpace mechanics (13.1, A1) | R0_5 §9 added at implementation depth: §9.1 the sole object-free choke point (`destroy_cspace` phase 3 — `SYS_CNODE_REVOKE` never frees objects); §9.2 kernel-provisioned backing rule (no Vm-family page is a retyped child); §9.3 `teardown_rank` ordered multi-pass (Untyped→Vcpu→Vm→GuestMemory→residual; static order ⇒ a started pass always completes in one sweep, dynamic conditions preflighted); §9.4 vCPU park gate (`Parked`/`Entered{cpu}` + `dying` latch, CDT-revalidate-then-latch `run()` entry, fail-closed refusal with caller retry — no wait under `CAP_SPACE`); §9.5 guest-root liveness = park gate + second-level TLB rule (INVEPT / ASID-scoped flush); §9.6 per-VMCS `vmclear` on `last_cpu` iff ever-current + no per-`Vm` `vmxoff` + `EFER.SVME`-set-for-lifetime picked and justified; §9.7 failure/retry table + lock-order rule | `kernel/logs/solo-integration/13.1-a1-teardown-protocol-part1.cmd.txt` | forced-exit doorbell (never-exiting guest) is named deferred machinery, post-ratification |
| Teardown protocol part 2 — delegation-scoped ordering (13.2, A2) | R0_5 §9.8: delegation never pins — delegated caps are CDT children revoked in-scope at the delegator's phase-2 (mint-scope = revocation-scope, post-order children-first); object reclamation is last-*valid*-reference (validity-aware `object_referenced`, scoped to Vm-family objects); in-flight delegate `run()`s drain via the CDT-revalidation entry contract; ADR-0001/ADR-0002 consistency cited; `r05_vm_policy.rs` lifecycle-rules section (still doc-level, UNRATIFIED) | `kernel/logs/solo-integration/13.2-a2-teardown-protocol-part2.cmd.txt` | none named at design level; implementation is post-ratification |
| RING0_ROADMAP currency (13.3, B1) | "Próxima fase recomendada" names R0.5 (re-verdict is the real next gate); status tail records I.3A-R2 CLOSED / I.3B HOLD / R0.5 active gate / phases 9-12 one-liners | `kernel/logs/solo-integration/13.3-b1-ring0-roadmap-refresh.cmd.txt` | — |

## Phase 39 — the LDD-as-adversary row (39.1; status tail, no normative edit)

**Adversary class landed (status): the Linux Driver Domain
(LDD).** Roadmap 39.1 verbatim — *"THREAT_MODEL refresh: LDD as
an adversary (guest-RAM TCB honesty row; what a compromised
guest *can* reach — its devices' DMA within its `DmaDomain`,
its vsock peer — and what it cannot)"*. The class's normative
ruling lives at `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md`
(R-LDD-4, RATIFIED Phase 29.1); this tail names it where the
doc's adversary classes are read — the "Adversários potenciais"
row above predates the LDD charter and stays unchanged.

**Guest-RAM TCB honesty — what the kernel must never trust
about guest RAM.** Guest RAM is the adversary's own address
space: every value the door layer reads back out of it — DDENV
contents, virtqueue descriptor/ring contents, cfg-space
contents — is adversary-controlled input. R-LDD-4 verbatim:
*"The kernel therefore treats data crossing from the LDD
(D3/N1 replies, virtqueue contents) as hostile input — the
same rule that already binds `virtio-core` consumers (EN-03,
typed errors, no silent success)."* The trust class is the
R0_8 §7.3 honesty row verbatim: *"`vmm` (and therefore the
guest) is in the guest-RAM TCB for the frames it holds, and in
the DMA TCB of its `DmaDomain` for the devices it claims. It
is **not** in the kernel TCB, the capability TCB, or any other
domain's TCB."*

**The compromised guest's reach (R-LDD-4 verbatim):** *"its
own guest RAM, DMA within its `DmaDomain` (GPA-identity mapped
guest RAM — INV-PT-1), its vsock peer (`vmm`), and whatever
the services it publishes accept as input."* INV-PT-1's
bookkeeping — `vmm_smoke/src/pt/bookkeep.rs` gating attach on
`dma_map == gmem_map` (H-pinned `r32_3`, TCG-exercised
32.4/32.6) — is the containment the fault verdict below
exercises.

**Its boundary (R-LDD-4 verbatim):** *"It cannot reach: other
domains' memory, capabilities it was not delegated, the
kernel, other devices."*

**Cross-references.** The **37.2 containment verdict** — the
emulated proof that the boundary's DMA half holds (QEMU 6.2
`intel-iommu` under TCG, `tools/run-r37-2-tcg.sh`,
`kernel/logs/r37-2/ptvblk-ir1/`; sidecar
`kernel/logs/solo-integration/r37-2-tcg.cmd.txt`):

```text
[P37-FAULT] delivered unit=0 frcd=0 sid=0x0018 did=Some(3)
      domain=2 class=Translation reason=0x0106 iova=0x8400000
[P37-FAULT] quarantine domain=2 did=Some(3)
      containment_confirmed=true
[P37-FAULT] domain=2 lifecycle Active -> Quarantined
      fault_count=1 containment_confirmed=true
```

A device claimed into the guest's `DmaDomain` DMA-read an
unmapped IOVA (`0x8400000`, outside every mapped window and
the named aperture) and the domain was contained to
`Quarantined` — `containment_confirmed=true` — while the
kernel and other domains' memory stayed out of reach.

**Forward reference:** the Phase-**39.2** external adversarial
audit brief cites this row as its adversary definition — its
scope is the surface this adversary drives: `vmm` exit
dispatch, the virtio-pci/virtqueue models, the D3/N1 wire,
`GMEM_MAP_IOMEM` + INV-PT-1, the `VCPU_KICK` races (the
A-36-1 latch/IPI/fold door — `kernel/src/vm.rs` :1523+,
`kernel/src/syscall/mod.rs:5138`), and the MSI-X table
intercept legs (`SYS_INTERRUPT_MSI_BIND`, A-36-2 row 77 —
`kernel/src/syscall/mod.rs:5402`; the claimed-IoMem table
walks in `vmm_smoke/src/pt/msi.rs`).

**Evidence honesty (P39-R4 / R-LDD-9).** The verdict above is
**TCG-proven on the emulated VT-d backend** — it proves the
emulated path only, never a hardware claim. No guest executes
under TCG (MissingInvariantTsc — DQ-29-1's answer stands);
every guest-executing or silicon leg stays K/HW-parked
run-ready under `kernel/logs/` (the carried inventory at
`r38-k`/`r38-hw`; the phase's own parked records land as its
lanes produce them). This row is doc-only — zero `kernel/src`,
zero ABI rows (P39-R5).

## Known-open gaps (do not claim closed)

- **C2 priority inheritance enablement:** the ratified-amended implementation LANDED under `pi-inheritance` + `pi-inheritance-order` (phase 11, verified boundaries above) — but **neither gate is enabled in the default profile**; enablement is its own ratified step and remains with the architect. The default binary is unchanged (identity evidence in 11.1/11.3).
- **I.3B multi-AP runtime:** E1 re-review on the R2 baseline returned `HOLD`; multi-AP KVM evidence is host-gated.
- **Registry server reply-failure fragility (10.1 finding):** FIXED 2026-09-07 (PLAN-PHASE11 11.4) — the hardened loop logs a failed REPLY_RECV and re-arms its receive (D3b provider-thread discipline); boot-verified against a real mid-call client death (`[REG] reply-failure tolerated: PASS`). Moved to the Phase 11 verified boundaries table.
- **D1/D2/D3 storage-profile boot runtime:** sandbox QEMU 8.2.2 cannot emulate the profile's VT-d level-4 context programming (machine reset after broker grant; control-proven pre-existing by stash in 9.4); the runtime markers — `[D2] write+readback: PASS`, `[D3] multisector stream: PASS bytes=768 ops=1`, `[D3] vfs server: mount ok`, `[D3] client read via server: PASS bytes=768` — run owner-side (WSL2 QEMU); the commands are recorded in the respective sidecars (c1-d2-write-path, c2-d3a-multisector-streaming, c3-d3b-vfs-server).
- **D3 concurrency + bulk-data discipline:** DISPOSTO 2026-09-08 (PLAN-PHASE12 12.6, Adenda C2 on ADR-0009) — explicit deferral with named entry criteria (second real VFS client; measured chunk-stream bottleneck; storage leaving host-gate) + a bounded future-shape sketch (sender_tid requester table; vision/llm granted-frame bulk channel). The provider/vfs_server chunk protocol remains single-client/single-requester by construction; the owner-side D3b run should still confirm cap transfers COPY at the SEND boundary (the move-vs-copy semantics note in c3-d3b-vfs-server.cmd.txt).
- **R0.5 common virtualization ABI:** remains **UNRATIFIED** — Phase 12 supplied the checklist disposition table (R0_5 §7.1), the backend mapping audit (§8), the VmExit coverage + decode proof (§8.3, r05_vmexit_decode.rs), the capability-rights policy note (shared/src/r05_vm_policy.rs), and the teardown composition audit (§8.4, gaps G-B3-1..G-B3-5). Two §7 items are unmet by construction (architect approval; teardown-law merge is post-ratification implementation). No `Vm`/`Vcpu`/`GuestMemory` objects, syscalls, cap types, or feature gates exist; PI inheritance stays out of the default profile. **Architect verdict rendered 2026-09-08 (R0_5 §7.2): UNRATIFIED — HOLD** — the §1.5 teardown ordering law carried design-level gaps (G-B3-2..5: the vCPU stop handshake, the guest-root liveness gate, per-Vm hardware teardown + SVME policy, delegation-scoped ordering were unspecified mechanisms, not missing code). **Phase 13 (2026-09-08) executed the named path:** §9 teardown protocol resolves all five gaps at design level (§9.3 teardown rank, §9.4 park gate, §9.5 guest-root liveness, §9.6 per-VMCS vmclear + SVME-set-for-lifetime, §9.8 delegation-scoped ordering) plus the §1.5 expressibility amendment. **Architect re-verdict rendered 2026-09-08 (R0_5 §7.3): HOLD continues, narrowed** — the five named gaps verified resolved at design level, but the re-review found three residual specification defects inside §9 (R-13-1 `Entered` runner-death transition, R-13-2 per-entry detach in the `vcpu_table` drop, R-13-3 flush-set coverage for migrated vCPUs). **Phase 13.5 landed the clauses; architect final verdict rendered 2026-09-08 (R0_5 §7.4): RATIFIED-AMENDED** — the ABI is ratified with three binding write/hygiene-discipline amendments applied in place (A-13-1 `active_vcpu` atomic-or-self-lock write discipline; A-13-2 the run-CPU history mask is an atomic bitmask OR'd under the vCPU lock; A-13-3 a `Vcpu` free clears its `vcpu_table` slot). Deferred machinery stays deferred and named: forced-exit doorbell (§9.4), per-CPU live-`Vm` count for a future VMXOFF/SVME-restore path (§9.6). Implementation remains post-ratification work — nothing was implemented by these verdicts.
- **SYS_CALL/SYS_REPLY_RECV word-parity:** **CLOSED — ADR-0010 RATIFIED-B (architect verdict, 2026-09-08):** the asymmetry is the final contract — replies carry word0+label+≤3 caps, enforced fail-closed on both sides; bulk reply data uses the service chunk stream (ADR-0009) or a granted frame. Policy note in `shared/src/syscall_abi.rs`.
- **F-E3-3/F-E3-4/F-E3-5** — DISPOSTO 2026-09-07 (PLAN-PHASE11 11.5): the dispositions are recorded in HYPERVISOR_STATE.md (E3) and the R0.5 ABI doc §4 (entry-state fields backend-private; launch-time host-state revalidation contract). F-E3-1/F-E3-2 remain FIXED (2026-09-06, PLAN-PHASE9 9.3).
- **F-E3-1 VMX host TR base:** FIXED (see Phase 9 table); multi-AP runtime exercise of VMX remains host-gated.
- **AUD-055 context-switch window — historical Solo disposition, CLOSED (bounded):** the outgoing TCB now
  stays `SwitchingOut` with `active_on_cpu` set until the incoming context
  publishes a `(index, generation, epoch)` completion; delete, claim, wake,
  migration and reply paths reject a switching-out or stale occupant. The
  deterministic pre-fix failure and the fixed host policy are recorded in
  `R0_1F_THREAD_LIFETIME_CONTRACT.md` and
  `kernel/logs/solo-integration/aud055-repro-pre-fix.cmd.txt`. Remaining
  dependency: live `-smp 4` KVM/hardware evidence for the assembly handoff;
  TCG BSP-only is not a multicore proof. The Solo model results do not
  certify the merged Wave scheduler or its full host suite.

## Bounded AUD dispositions

- **AUD-050 zero-permission DMA authorization — FIXED (bounded):** `DmaDomainAuthority::authorize` rejects prohibited permissions before the range walk; the Phase 7 B1 regression covers Pinned and Bounce paths. See the verified-boundaries table above.
- **AUD-047 AMD multi-unit IOTLB flush — FIXED (bounded):** `amd_vi::flush_domain` invalidates every AMD unit and fails closed on per-unit poll exhaustion. Multi-unit runtime remains host-gated because QEMU exposes one IVHD; see the verified-boundaries table above.

## Limitações, decisões pendentes e atualização

Faltam ownership de device, interrupt remapping, lifecycle vCPU e fault injection. Atualizar antes de cada capability privilegiada, device model ou alteração ABI.
