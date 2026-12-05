# Kernel invariants
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Transformar pressupostos do kernel em contratos testáveis com IDs estáveis.

## Estado e âmbito

**Scaffold (Phase-20 refresh, 2026-09-12 — tabela re-avaliada linha a
linha contra o código pós-Phase-19, `707ba97`).** Âncoras atuais:
`cap/space.rs` (`cap_usable`:918, `resolve_ipc_send_caps`:1092,
`revoke_cap_in_slot`:3260, `deposit_ipc_caps_transactional`:3388,
`reclaim_pass`:4455, `unmap_frame_translations`:4980,
`orphan_sweep`:5267), `cap/capability.rs` (`created_cap_rights`:282,
`mint`:410), `cap/cdt.rs` (`revoke`:135, `is_valid_at`:204),
`mm/vmm.rs` (`unmap_page`:549, `CREATED_VSPACES`:930,
`destroy_vspace`:993), `mm/tlb.rs`
(`flush_vspace_invalidations_batched`:280, `handle_tlb_shootdown_ipi`:407),
`sched/scheduler.rs` (`delete_thread` stack reclaim ~:3080, placement e
run queues), `ipc/endpoint.rs`, `loader/elf.rs:54-84`, e a superfície
`iommu`/`dma_domain`/`broker`. A presença de código não prova todos os
invariantes — a última coluna regista a lacuna REAL restante, que alimenta
a lista "R0.9 audit scope" no fim deste documento.

| ID | Invariante | Âncoras | Evidência atual | Estado R0.9 / lacuna real |
| --- | --- | --- | --- | --- |
<<<<<<< HEAD
| CAP-001 | Rights nunca aumentam por derivação | `capability.rs:282` `created_cap_rights` (A-19-4: first-cap = family mask ∩ authority; `REVOKE` quando legal; `EXECUTE` só da family mask), `capability.rs:410` `mint` (rights = self ∩ pedido, gate `GRANT`, contenção de sub-range IoPort/Interrupt), `space.rs` mint/copy/move + `insert_cap_slot` EXECUTE ban p/ vm-family/dma-domain | `r19_rights_a1` (matriz de masking na criação), `cap_rights_*`, `cspace_authorization_failures_and_rights_reduction_use_real_operations`, `cspace_move_checks_destination_before_removing_source`, unit `mint_rejects_inverted_ioport_subrange`/`mint_without_grant_is_rejected`; runtime `cspace_dispatch_self_test` (R0.1B) | **discharged-with-evidence** (modelo software; 19.7/A-19-4 + REV-01). Lacuna real: varredura de completude — provar que TODO creation site passa por `created_cap_rights` (item da sweep 20.5) |
| CAP-002 | Revoke invalida descendentes e slots | `cdt.rs:135` `revoke` + `is_valid_at`:204 (node,generation), `space.rs:3260` `revoke_cap_in_slot` (sweep + trigger R-19-3), `reclaim_pass`:4455 (Phase A removal incondicional, Phase B best-effort), `orphan_sweep`:5267, `destroy_cspace`:4356 total sweep; REV-06 generation-authoritative em cada passo | `cdt_revoke_*`, `r19_identity_a2` (node-id reciclado recusado, derive contra parent reciclado, sweep total foreign), `r19_reclaim_a1/a2/a3/b1` (trigger, orphan sweep, no-op generation-exact), `r19_b4`; commits 19.3/19.4, 19.8/19.9, 19.10, 19.13 | **discharged-with-evidence**. A antiga lacuna "object destruction" fechou com o reclaim pass + orphan sweep. Lacuna real: reclaim de objectos com corpo hardware (DmaDomain quiesce: DTE re-point / IOTLB flush / bounded poll) é DEFERRED — G-19-1, ruled R-20-1 |
| CAP-003 | Handle stale não resolve autoridade | `ObjectHandle`(id,generation) em todos os lados use-side; `cap_usable`:918 (slot generation match + CDT edge válido); resolvers recebem `Capability` completo e revalidam dentro do `CAP_SPACE` hold (:3981-4143): TCB `fault_handler`/`cspace_root`, IRQ bindings, snapshots IPC, raiz de depósito; tripwire de inserção `insert_cap_slot`:948 | `r19_identity_a1..a4` + série CAP-003-A..F (ADR-0001); commits 19.3/19.4 (R-19-1) + 19.12 (REV-01 — generation-exact em todo use point) | **discharged-with-evidence**. Lacuna real: completude da migração — sweep barata por resolvers use-side que possam ter ficado bare-id (item 20.5); hoje não há resolver conhecido fora do modelo |
| IPC-001 | Endpoint exige capability autorizada | dispatcher `lookup_typed_cptr`/`lookup_cptr` + gates de rights; `resolve_send_caps` `helpers.rs:396` → `resolve_ipc_send_caps` `space.rs:1092` (revalida (id,gen)+edge dentro do hold); `deposit_ipc_caps_transactional`:3388 (raiz do receiver generation-exact, all-or-nothing) | `ipc_endpoint_*`, `ipc_cap_deposit_*`, CAP-003-B/D snapshot tests; bringup self-tests; runtime R0.1B.3 (SEND/RECV apenas) | **nunca auditado adversarialmente.** Phase 19 migrou os resolvers por interação (REV-01) mas os data paths IPC não tiveram pass adversarial próprio — send/recv/call/reply cap resolution, cap deposit, endpoint/notification lifecycle (escopo 20.5). CALL/REPLY_RECV ABI parity continua em aberto (documentado R0.1B.3) |
| IPC-002 | Sender/receiver não ficam inconsistentes | `endpoint.rs` rendezvous + queues; deferred completion (`pending_ipc`, `pending_send_error`); `select_max_effective`/`unlink_ordered_already_locked` (pi-inheritance-order, off por omissão) | `ipc_rendezvous_interleavings_*`, `ipc_and_notification_cleanup_*`; runtime R0.1B.3 single-CPU; R0.1C mailbox contract host | **lacuna SMP/timeout REAL:** live SMP races nunca executados; wakeup-ownership, timeout paths e interacções com reclaim de endpoints/notifications com waiters bloqueados — escopo 20.5. PI paths = compile+review apenas |
| IPC-003 | Cap transfer valida rights/tamanho | `deposit_ipc_caps_transactional` (valida tudo antes dos slots do receiver ficarem visíveis); `SYS_FRAME_MAP/UNMAP/PROTECT` rights gates; `MAX_EXTRA_CAPS`=3 | host deposit tests (zero/1/3 caps, falhas por posição, destinos sparse, commit de 3); runtime R0.1B.3 fault matrix | **fuzzing nunca feito.** Validação coberta por testes determinísticos, não por adversarial — escopo 20.5 |
| SCHED-001 | Thread executa numa CPU | `scheduler.rs` placement/`do_switch_inner`, `active_on_cpu`, RemoteDispatch mailboxes (R0.1C), `mark_inactive_threads_stale` | `scheduler_model_*`/`scheduler_placement_*` (29 host); fixture finito R0.1C.2 `-smp 4` (3 TCBs) | **nunca auditado adversarialmente.** Placement sob migração live, wakeup races, saturação de mailbox, interleavings fastpath/slowpath — escopo 20.5. Sem prova de fairness/topologia arbitrária |
| SCHED-002 | Thread não ocupa duas run queues | `scheduler.rs` queue membership + delivery/migration rollback | idem | idem — a prova existente é fixture-bounded |
| MM-001 | User não mapeia kernel; W^X | `elf.rs:54-84` (`segment_page_flags` USER\|PRESENT sempre, `merge_page_flags` recusa W+X); metade inferior zerada / superior kernel copiada em `create_new_vspace`:749; `decode_frame_page_flags` no map path | build-level + revisão | **negative tests ausentes:** ELF malicioso (vaddr na metade kernel, overlap W+X, overflow vaddr+filesz) sem cobertura dedicada; loader fora do harness host — escopo 20.5 (non-DMA MM surface) |
| MM-002 | Revogação de mapping exige ACK de todos os CPUs online antes de reclaim | `tlb.rs` protocolo completo (request serializado, Release-publish, ACK bits AcqRel por CPU, exact-mask + `ACK_FOR_ID`, timeout terminal); `vmm.rs:549` `unmap_page` → `flush_vspace_invalidations_batched`; `PAGE_TABLE_EDIT_LOCK` abrange edit+shootdown; consumidores: `unmap_frame_translations`, `SYS_FRAME_UNMAP/PROTECT`, `delete_thread`, `release_provisioned_user_stack`, guard de `destroy_vspace` | host `tlb_target_selection_*` + modelo `tlb_protocol`; runtime QEMU r01d (two-CPU ACK, stale eliminado, no-reclaim em timeout, serialização concorrente); 20.2 adiciona a perna frame-unmap→shootdown (ou registo de limitação) | **bounded 4-CPU** (`MAX_ONLINE_TLB_CPUS`=4); hotplug e reclaim de frames de page-table adiados. Edge da análise 20.1 (re-drive via translate→None) **fechada em 20.6d** — `shootdown_pending` + `retry_vspace_shootdown`. Metade guest (EPT/NPT) = **G-19-2b**, hardware-gated |
| VIRT-001 | VMCS/VMCB pertence a vCPU | `vmx.rs`/`svm.rs` estado por-vCPU; latch `VcpuRunState` + `active_vcpu` (§9.4); `reclaim_pins` `VcpuInFlight` | histórico + pins R-19-3 | **modelo vCPU nunca auditado adversarialmente;** run paths (vmlaunch/vmrun) host-gated — host-gated opens do plano carregam |
| VIRT-002 | Unknown exit termina seguro | handlers VMX/SVM + guest_control policy | parcial | **hardware atual** — a exit surface só foi exercida em modelo/fixture |
| DMA-001 | DMA requer domínio válido | `dma_domain_map`/`unmap` `space.rs:1912/2019` (exact-range, revoked-domain recusado via token generation-exact); dispatch `SYS_DMA_MAP/UNMAP` `mod.rs:4439+` (arg order pinned F-6); lifecycle Quiesced/Quarantined | `r06_iommu_b1` 19/19 (map/unmap, exact-range, revoked-domain); F-12 honesty tests | **parcial:** a validação é software-model sobre o registo de IOVA — nenhum backend IOMMU programado (`iommu-program` gated; A-18-a/c sem writer de produção). "DMA requer domínio" contra um DTE vivo nunca foi provado em hardware |
| DMA-002 | Ownership precede passthrough | broker token machinery (`issue_dma_attachment`, `attachment_epoch`, `broker_token`, detach (device,domain,generation)-scoped) — implementado+testado (19.17) | `r06_iommu_b1` broker surface | **unproven como propriedade de sistema:** o mecanismo existe mas o caminho de attach que o exercitaria não existe (`issue_dma_attachment` sem call site, `attached_devices` sem writer) — design-gated até `iommu-program`/post-IR attach |
=======
| CAP-001 | Rights nunca aumentam por derivação | `capability.rs:220-257` | self-test gated | teste concorrente |
| CAP-002 | Revoke invalida descendentes e slots | `cdt.rs:112-174`, `space.rs:846-885` | self-test gated | object destruction |
| CAP-003 | Handle stale não resolve autoridade | CSpace lookup | parcial | generation/lifetime |
| IPC-001 | Endpoint exige capability autorizada | `syscall/mod.rs:47-123` | bringup gated | adversarial |
| IPC-002 | Sender/receiver não ficam inconsistentes | `endpoint.rs:248-302` | bringup gated | SMP/timeout |
| IPC-003 | Cap transfer valida rights/tamanho | `syscall/mod.rs:64-110` | parcial | fuzzing |
| SCHED-001 | Thread executa numa CPU | `sched/lifetime.rs`, `scheduler.rs` (`claim_next_inner`, `begin_switch_out_locked`) | `aud055_*`, `scheduler_placement_*` | stress SMP em hardware/KVM |
| SCHED-002 | Thread não ocupa duas run queues | `sched/lifetime.rs`, `scheduler.rs` (`enqueue_ready_identity`) | `aud055_*`, `remote_smp_handoff_*` | migração concorrente em hardware/KVM |
| MM-001 | User não mapeia kernel; W^X | `loader/elf.rs:54-222` | build | negative tests |
| MM-002 | Revogacao de mapping exige ACK de todos os CPUs online antes de reclaim | `mm/tlb.rs`, `mm/vmm.rs` | host R0.1D + QEMU feature | bounded 4-CPU contract; hotplug/table reclaim deferred |
| VIRT-001 | VMCS/VMCB pertence a vCPU | `vmx.rs:2458-2532`, `svm.rs:1523-1555` | histórico | modelo vCPU |
| VIRT-002 | Unknown exit termina seguro | handlers VMX/SVM | parcial | hardware atual |
| DMA-001 | DMA requer domínio válido | `iommu/mod.rs:221-289` | static | map/unmap real |
| DMA-002 | Ownership precede passthrough | ausente | nenhum | design/implementação |
>>>>>>> origin/solo-integration

## Decisões pendentes, limitações e atualização

Audit adversarial da superfície R0.9 restante (passo 20.5 — ver lista no
fim); contexto de reclaim thread para o corpo quiesce hardware (G-19-1 —
**ruled R-20-1**: dedicated kernel reclaim thread, implementação DEFERRED
à fase `iommu-program`); metade guest do shootdown de frame-unmap
(G-19-2b — INVEPT/ASID, hardware-gated); reclaim de frames de page-table
e CPU hotplug (adiados); deferral never-registered-vs-destroyed (C2-N1 —
tri-state lands em 20.3). Atualizar cada ID quando código, teste ou
garantia mudar.

## R0.1A host evidence (2026-07-11)

The deterministic host harness is `kernel/tests/r01a-host`. It imports the
production capability, CDT, IPC endpoint, scheduler placement, and TLB target
modules by path; its mutex and TCB facades only replace freestanding runtime
dependencies. Run it outside the workspace configuration directory:

`cargo test --manifest-path C:\\Users\\leo1l\\.gemini\\antigravity\\scratch\\veridian-os\\kernel\\tests\\r01a-host\\Cargo.toml -- --test-threads=1`

The command above runs all 14 host tests. Individual test names are listed
below; `Proved by model test` means a finite deterministic test, never a formal
proof. The harness is a standalone Cargo workspace, so it does not inherit the
root `build-std` configuration or alter the normal kernel build.

| ID | Host test(s) | Status | Limitation / blocker |
| --- | --- | --- | --- |
| CAP-001 | `cap_rights_*`, `capability_destination_requires_a_writable_cnode` | Proved by model test | Full CSpace copy/mint slot transaction is compiled only. |
| CAP-002 | `cdt_revoke_*` | Proved by model test | CSpace object destruction and slot cleanup are compiled only. |
| CAP-003 | `cdt_revoke_invalidates_descendants_and_stale_nodes` | Blocked | No generation-safe external-handle model or CSpace lifecycle harness exists. |
| IPC-001 | `ipc_endpoint_*`, `ipc_rendezvous_interleavings_*`, `ipc_receiver_queue_*` | Proved by model test | Syscall capability authorization and cap-transfer validation are compiled only. |
| IPC-002 | `ipc_rendezvous_interleavings_*`, `ipc_and_notification_cleanup_*` | Proved by model test | Live SMP races and wakeup ownership remain unexecuted. |
| IPC-003 | `ipc_and_notification_cleanup_*` | Proved by model test | Endpoint/notification queue cleanup only; no full TCB reuse lifecycle. |
| SCHED-001 | `scheduler_model_*`, `scheduler_placement_*` | Proved by model test | The live run queues and context switches are compiled only. |
| SCHED-002 | `scheduler_placement_state_machine_*` | Proved by model test | Live migration timeout and wakeup races remain blocked on SMP integration. |
| MM-002 | `tlb_target_selection_*` | Proved by model test | No IPI acknowledgement or page-table reclamation guarantee. |

## R0.1B integration evidence (2026-07-12)

`kernel/tests/r01a-host` now executes real-module CSpace/CNode/CDT tests in
addition to the earlier endpoint model tests. Platform interrupt, PMM, and
thread-registry facades are present only to compile the freestanding module;
the tested CSpace tables, CNode pool, CDT, transfer, copy, mint, and revoke
implementations are production source. Run from outside the workspace config:

`cargo test --manifest-path C:\\Users\\leo1l\\.gemini\\antigravity\\scratch\\veridian-os\\kernel\\tests\\r01a-host\\Cargo.toml -- --test-threads=1`

The harness currently runs 28 finite host tests. It does not substitute the
syscall dispatcher, usercopy, scheduler registry, or mutex implementation as
evidence that those runtime components have been integrated.

The runtime integration command was run only in a disposable copy of the
checkout: `powershell -ExecutionPolicy Bypass -File .\tools\create-disk.ps1
-KernelFeatures bringup-self-tests`, followed by QEMU using that copy's
`target/esp` and `target/ovmf`. The serial log contained the markers recorded
below; no boot artefact in this checkout was used or modified.

| ID | R0.1B evidence | Status | Limitation |
| --- | --- | --- | --- |
| CAP-003 | `cspace_copy_mint_revoke_and_slot_reuse_*` uses real CSpace/CNode/CDT slots. | Superseded by R0.1B.1 | The earlier interpretation treated slot reuse alone as stale authority; ADR-0001 adjudicates it as expected slot semantics. |
| CAP-001 | `cspace_authorization_failures_and_rights_reduction_use_real_operations` and `cspace_move_checks_destination_before_removing_source` exercise production CSpace copy/mint/move validation. | Finite real-module host test | `current_cspace_root`, dispatcher framing, and usercopy are not host-executed. |
| CAP-001 | `syscall::cspace_dispatch_self_test` invokes production `dispatch` for copy/mint/move/revoke with the real CSpace and BSP TCB. | Temporary-artifact QEMU runtime integration test | Serial marker: `[SYSCALL] CSpace dispatcher self-test passed`; usercopy is not exercised by these CNode operations. |
| IPC-001 | `cspace_ipc_sender_resolution_*` exercises the production CSpace CPtr/GRANT resolver used by `resolve_send_caps`. | Finite real-module host test | Usercopy and current-thread dispatcher state are not host-executed. |
| IPC-003 | `ipc_cap_deposit_is_all_or_nothing_*` and `ipc_cap_deposit_handles_zero_repeated_sources_and_sparse_destinations` test zero/one/three caps, failures at each input position, repeated sources, sparse destinations, and a three-cap commit through the production CSpace/CDT transaction. | Finite real-module host test | SharedFrame side effects are explicitly rejected pending a separate map/unmap transaction. |
| IPC-002 | `bringup-self-tests` runs actual `THREADS`, endpoint, and notification index-reuse cleanup checks. | Temporary-artifact QEMU runtime integration test | Serial marker: `[IPC] All self-tests passed`; it does not establish SMP race coverage. |

The transaction takes CAP_SPACE before CDT; it validates all inputs, slots,
and CDT capacity before receiver slots become visible. `delete_thread` samples
and releases the thread lock before calling CSpace queue cleanup, then reacquires
the scheduler queue and thread lock. This is an observed local order, not a
global lock-order proof.

## R0.1B.1 CPtr adjudication (2026-07-12)

The previous R0.1B `CAP-003 Violated` result is preserved above as historical
evidence, but its interpretation is corrected. A CPtr is a caller's CSpace
guarded radix/slot address, not capability-object identity. Reuse by an actor
authorized to write that namespace is expected and does not alone create new
authority. See `decisions/ADR-0001-CPTR-IDENTITY-AND-SLOT-REUSE.md`.

| ID | Property | Evidence | Status |
| --- | --- | --- | --- |
| CAP-003-A | CPtr resolves only under the selected authorized CSpace. | `equal_cptr_values_are_resolved_within_the_selected_cspace_only` | Finite real-module host test. |
| CAP-003-B | Pending IPC uses resolved capability snapshots, not a later source slot value. | `pending_ipc_uses_a_capability_snapshot_not_a_later_source_slot_value` | Finite real-module host test. |
| CAP-003-C | Destination conflict is detected without overwrite. | `ipc_transaction_detects_a_destination_conflict_without_overwrite` | Finite real-module host test. |
| CAP-003-D | Revoked snapshot cannot commit as a derived receiver cap. | `pending_ipc_rejects_a_snapshot_revoked_before_commit` | Finite real-module host test. |
| CAP-003-E | Future internal stable identities must not use a re-resolved CPtr. | Inventory in ADR-0001 found no current persisted CPtr. | Contract adopted; future-audit gate. |

## R0.1B.3 Ring 3 IPC runtime evidence (2026-07-12)

The `r01b-runtime-ipc` temporary-artifact QEMU image exercised Ring 3
`SYS_SEND`/`SYS_RECV`, real usercopy, separate sender/receiver CSpaces,
zero/one/three capability transfer, invalid user buffers, and seven
deterministic pre-commit transfer failures. Its serial markers were
`[R01B3A] minimal rendezvous passed`, `[R01B3] ring3 send-recv words passed`,
`[R01B3] ring3 capability transfer passed`, `[R01B3] usercopy rejection
passed`, `[R01B3] transactional rollback passed`, `[R01B3] no partial wakeup
passed`, and `[R01B3] all runtime tests passed`.

The blocking-syscall contract is deferred completion: commit the transfer,
install `pending_ipc` in the matched receiver TCB, then make it runnable; the
resumed `SYS_RECV` takes it once and copies `RecvOutput` to user memory. The
feature-gated monotonic trace observed that order. A prior page fault was in
the echo fixture: a `for` loop emitted a call outside the mapped
`.echo_srv.text` payload. Replacing it with a local `while` loop fixed the
fixture; it was not a lost-pending IPC transition. This is runtime evidence,
not a formal proof or SMP-race guarantee.

When a sender is already queued and receiver-side transactional deposit fails,
the sender receives one deferred `u64::MAX` completion (`pending_send_error`)
instead of being requeued to later return success. The receiver receives the
failure without becoming runnable from a partial result. The feature-gated
runtime fault matrix exercised this path; the host harness has a finite order
regression for the error completion.

`SYS_SEND` has no ABI field for requested transfer rights; it transfers the
resolved source capability subject to its existing `GRANT` right. Therefore a
"requested rights above source" runtime case is not representable by this ABI;
rights monotonicity is covered by the production-linked host mint tests. The
runtime fixture rejects too many capabilities, null CPtr arrays, empty slots,
and invalid CPtrs. Destination occupancy, revoked snapshots, and source-slot
replacement are exercised by the production CSpace/CDT host transaction tests.

`SYS_CALL` and `SYS_REPLY_RECV` are not claimed by this SEND/RECV result. Their
current extra-word register contract differs from `SYS_SEND`; broad parity
requires a separate ABI-design subphase rather than silently treating this
coverage as equivalent.
| CAP-003-F | Persistent userland identity is above slot semantics. | ADR-0001 decision. | Provisional API contract. |

## R0.1C.2 runtime ownership evidence (2026-07-13)

`SCHED-001` and `SCHED-002` now have finite runtime evidence for the
feature-gated three-TCB fixture: a TCB remains source-owned while running,
delivery clears migration state under the TCB lock, and deadline rollback
restores one source placement. Three temporary QEMU `-smp 4` boots passed all
mandatory markers. This does not prove generic scheduler fairness, arbitrary
topology, endpoint priority inheritance, or TLB acknowledgments.

## R0.1C mailbox and migration hardening (R0.1C.1, 2026-07-12)

`RemoteDispatch` defines the bounded remote-mailbox outcome used by scheduler
handoff paths: accepted delivery grants the target the next runnable placement;
rejection retains or restores the source placement. The scheduler does not
ignore a full `PUSH_MAILBOXES` enqueue, and mailbox draining takes the normal
TCB lock instead of discarding an entry solely because `try_lock` observed
contention. Affinity migration and work stealing restore source assignment and
queue membership when the target mailbox refuses the transfer. FPU ownership is
retained when its TCB is busy, so a migration is not completed with unsaved
state.

The isolated host harness passes 29 tests, including
`remote_smp_handoff_never_drops_or_duplicates_a_runnable_thread`. Kernel debug
and release builds compile. A disposable QEMU `-smp 4` run booted APs 1, 2, and
3 and reached the loader. This is integration evidence for AP startup after the
change, not a mailbox-saturation, contended-TCB, wakeup-race, or migration
stress proof. R0.1C remains in progress; TLB acknowledgements remain R0.1D.

R0.1C.1 documents the production MPMC contract, every producer and consumer,
and the aliasing boundary in `R0_1C_1_MPMC_MAILBOX_CONTRACT.md`. Its public-API
host regression covers exact capacity, wraparound and true 2P/2C delivery
without loss or duplication. The feature-gated QEMU smoke reaches bounded
saturation before interrupts, then proves a unique AP3-to-BSP queue delivery
and the existing AP3 PULL_TASK wakeup after `STI`, with no `#UD`. It does not
claim a legitimate TCB migration. The prior duplicate live-TCB injection hook
remains removed.

## R0.1D TLB acknowledgment update (complete bounded contract)

`MM-002` now has a serialized request, Release publication before vector 251,
per-CPU AcqRel ACK bits, exact-mask completion, and terminal timeout. The
provisioned-stack destroy path no longer frees after `unmap_page_no_flush`.
The temporary `r01d-tlb-ack` fixture observed remote frame A then frame B after
a remap, two concurrent BSP/AP3 unmaps serialized by the page-table edit lock,
and post-ACK reclamation. Three isolated QEMU runs passed every normal marker;
the paired terminal feature withheld AP3 and halted after the no-reclaim marker.
`tools/verify-r01d-log.ps1` checks the paired serial evidence.

## R0.1E base-boot and CR3-target invariant (2026-07-15)

`RIP=0x7005` was a truncated kernel return address, not a Ring 3 mapping or
TLB fault: `0xffff_ffff_8000_7000+5` is the return after a call in
`CapabilitySpace::alloc_object<TcbObject>`. CR2 `0x8056ac01` was likewise a
truncated kernel-stack address. Debug frames of `dispatch` (0xb798) plus
`create_managed_user_thread` (0x53c0) exceeded the old fixed stack. The new
128 KiB stack has a compile-time lower bound including an 8 KiB interrupt
reserve; the target config also uses `no-redzone`.

For a PML4 edit, the initiating CPU invalidates locally and a remote CPU is
targeted iff its active CR3 or pending pre-switch CR3 equals the edited root.
Pending precedes the CR3 write and is cleared only after active publication.
ACK equality and no-reclaim-on-timeout remain the R0.1D invariant.

## R0.2A MADT shadow invariant

MADT is untrusted bounded firmware input. R0.2A validates it before record
iteration and normalizes it without changing AP startup, LAPIC/IOAPIC access,
interrupt routing, timers, x2APIC state, scheduler queues, or TLB limits. BSP
is selected by the current CPUID APIC ID, logical CPU 0 is always that BSP, and
at most four enabled CPUs are selected deterministically. Any unsafe or
unsupported shadow classification blocks R0.2B consumption.

R0.2A.1 adds a separate logical selected/ready/online barrier. AP completion
Release-publishes ready and online only after local scheduler setup; the BSP
uses Acquire reads. The pre-existing TLB online mask is not widened or given a
new meaning by this diagnostic contract.

## R0.2B-T host-model invariant

`smp_bootstrap_model` is a pure, bounded no_std contract and is not called by
the live bootstrap. It permits only `LogicalCpuId` values 0--3 for masks and
resource ownership, retains APIC IDs as `u32` identity, and selects an xAPIC
type-0 enabled BSP plus bounded APs deterministically. A stale/duplicate ACK,
illegal state transition or epoch overflow is rejected. Before INIT the model
permits BSP-only fallback; after INIT it makes the slot non-reusable and yields
terminal failure. Scheduler, mailbox, TLB and ICR helpers consume logical IDs
only. Host evidence is finite and does not change live AP/TLB/scheduler state.

## R0.2B-I.1 frozen logical-topology invariant

With `r02b-i1-logical-topology`, the selected MADT plan is frozen once before
SMP startup. `LogicalCpuId`, not raw APIC ID, is the runtime array and mask
key; APIC is resolved only at the xAPIC ICR boundary. AP Rust entry must resolve
its observed APIC ID before publishing TLB or scheduler state. The unchanged
fixed INIT/SIPI sequence is gated to its dense compatible subset; otherwise the
system remains BSP-only. See `R0_2B_I1_LOGICAL_CPU_INTEGRATION.md`.

## R0.2B-I.2 serial slot invariant

The AP bootstrap slot has a stable `repr(C)` payload and separate Release/
Acquire control state. Full-width CR3, stack, entry and per-CPU values are
immutable after publication. A matching logical ID, APIC ID, topology epoch and
attempt epoch are required before TLB/scheduler online publication; `Online`
requires `SchedulerReady`. Post-INIT failure quarantines the slot.

## R0.2B-I.3A pre-IF deadline invariant

Before INIT, SMP is admitted only when CPUID exposes an invariant TSC and a
non-zero, checked frequency from leaves 0x15/0x16. The BSP alone reads the
ordered TSC and converts named INIT/SIPI and AP-progress windows to checked
absolute deadlines. Missing clock capability is BSP-only before INIT; after
INIT, expiry is terminal and quarantines the I.2 slot. No cross-core TSC
synchronization, MADT selection, or online/TLB ownership is implied.

## R0.2B-I.LC A.1 selected-target invariant

When `r02a1-topology-reconcile` is enabled and `r02b-i1-logical-topology` is
not, AP boot targets are exactly the non-BSP logical IDs whose bits are set in
the A.1 selected mask after `r02a1_configure`, each resolved to its published
APIC ID. Iteration is by bit test over logical indices, never by
`1..count_ones()`. Unselected logical CPUs must receive zero payload, INIT,
SIPI, and attempt markers. An invalid snapshot is BSP-only before any AP
attempt.

<<<<<<< HEAD
## R0.9 audit scope (Phase 20.1 output — alimenta o passo 20.5)

Resultado da re-avaliação linha a linha da tabela acima contra o código
pós-Phase-19 (`707ba97`). Âmbito ratificado por Ruling R-20-2
(`PLAN-PHASE20.md`): a superfície coberta pelos três reviews da Phase 19
(cap lifecycle, reclaim pass, DMA domain, broker) fica FORA do escopo,
excepto como contexto de interacção.

**Dentro do escopo (nunca tiveram pass adversarial próprio):**

1. **IPC data paths sob o modelo generation-exact** — `SYS_SEND`/`SYS_RECV`/
   `SYS_CALL`/`SYS_REPLY_RECV` cap resolution (`resolve_send_caps` →
   `resolve_ipc_send_caps`), `deposit_ipc_caps_transactional`
   (all-or-nothing, generation-exact receiver root), endpoint/notification
   lifecycle sob reclaim com waiters bloqueados, badge handling,
   `pending_ipc`/`pending_send_error` deferred-completion transitions,
   e a paridade ABI CALL/REPLY_RECV vs SEND/RECV (lacuna documentada em
   R0.1B.3). Cobre IPC-001/002/003.
2. **Scheduler placement invariants** — SCHED-001/002 sob migração live,
   wakeup races, saturação de `RemoteDispatch` mailboxes, interleavings
   fastpath/slowpath, ordenação `do_switch_inner`, e a interacção de
   `mark_inactive_threads_stale` com o lifecycle de TCBs.
3. **Superfície MM não-DMA fora do caminho `destroy_vspace`** —
   `loader/elf.rs` (negative cases: vaddr na metade kernel, overlap W+X,
   overflow vaddr+filesz), `map_page`/`unmap_page` flag validation,
   `create_new_vspace`, `SYS_VSPACE_MAP_FRAME`/frame map/unmap/protect
   argument e rights validation, `usercopy` bounds, PMM (`pmm.rs`) fora do
   caminho já revisto. Cobre MM-001 e a parte não-DMA de MM-002.
4. **Completeness sweeps (baratas)** — (a) todo resolver use-side passa por
   `cap_usable` (nenhum bare-id restante); (b) todo creation site passa por
   `created_cap_rights`; (c) todo caminho que remove translations passa por
   `flush_vspace_invalidations_batched` ou está documentado como excepção.

**Edges concretas já observadas durante a análise 20.1 (input ao audit):**

- **MM-002 re-drive (RESOLVIDO em 20.6d / F-20-4):** a janela
  translate→None num frame retido foi fechada — o record ganha
  `shootdown_pending` e o re-drive re-executa o shootdown ACKed
  (`retry_vspace_shootdown`); ACK ⇒ drop, timeout ⇒ retain (bounded
  leak, fail-closed), owner destruído ⇒ drop via tombstone. Detalhe no
  R0.1D contract, F-20-4 update section.
- **C2-N1 (resolvido em 20.3):** conflação never-registered/destroyed em
  `vspace_is_registered` — listada aqui só para rastreabilidade.
- **G-19-2 (disposto em 20.2):** a metade VSpace do shootdown cross-CPU
  já existe (disposição + evidência em 20.2); a metade guest EPT/NPT é
  hardware-gated (G-19-2b).
- **G-19-1 (ruled R-20-1):** modelo de contexto ratificado; implementação
  deferida à fase `iommu-program` — o audit não deve reabrir o ruling,
  mas o drain software actual permanece revistável como contexto.

## Phase 20.6 corrective cycle — F-20-1..F-20-10 dispositions

Ciclo correctivo sobre `AUDIT-EXTERNAL-PHASE20-2026-09-12.md` (sete
commits, `7ff785e`→`c64b6ae`; sidecars `r20-6a..g` em
`kernel/logs/solo-integration/`).

| Finding | Disposition | Evidence |
|---|---|---|
| F-20-1 timer ghost-enqueue | CLOSED — push gated on `is_ipc_timeout`; steal scan requires Ready+!migrating | `[F201]` TCG -smp 2; `54d1073` |
| F-20-2 bare root-CNode ids | CLOSED — `ObjectHandle` + `slot_matches_handle` gate inside the hold at every capability-bearing entry (~20 arms + retained-cap IPC fastpaths via `lookup_slot_cap_gated`); stamps store handles | `r20_f20_2` host; `7ff785e` |
| F-20-3 vspace-destroy lock-free | CLOSED — `destroy_vspace` under `CAP_SPACE → PAGE_TABLE_EDIT_LOCK` (+ tombstone re-check in-hold); order documented in vmm.rs | `[A1]` TCG; `31abd46` |
| F-20-4 shootdown re-drive drop | CLOSED — `shootdown_pending` records re-drive the acknowledged shootdown; ACK drops, timeout retains, destroyed owner drops | `r20_f20_4` host; `ac5b8db` |
| F-20-5 add_mapping silent drop | CLOSED — `add_mapping → Result`; both map arms pre-check `has_mapping_capacity` before `map_page` + defensive PTE rollback | `r20_f20_5` host; `2494b61` |
| F-20-6 destroy lost wakeup | CLOSED — drain-and-fail in `free_residual_object` (single funnel); waiters wake with `SYS_ERR_OBJECT_DESTROYED` (`u64::MAX-10`, user-approved ABI) | `r20_f20_6` host; `740b8f1` |
| F-20-7 signal two-hold race | CLOSED — `signal_and_consume` pops+consumes in one hold; T2 dying filters ported to notification queues; DMA-fault notify now unblocks its waiter | `r20_f20_7` host; `740b8f1` |
| F-20-8 commit-window expiry | CLOSED — `commit_pending_ipc`/`commit_reply_link` recheck gen+state+!timed_out in the commit hold; timeout/destroy resumes consume-and-clear `pending_ipc`/`reply_thread`/`pending_send_error` | `[F208]` TCG; `740b8f1` |
| F-20-9 map_page panic | CLOSED — shootdown timeout rolls back the just-installed PTE and returns Err | `[F209]` TCG; `ac5b8db` |
| F-20-10 PMM double-free blind | CLOSED — ownership bitmap over managed ranges, live after direct-map finalize; `NotOwned`/`DoubleFree` typed errors without accounting inflation | `pmm_reservation` host; `31abd46` |
| Parallel-run flake (§5 hygiene) | CLOSED — single `HARNESS_TEST_LOCK` + phys-keyed `TABLE_POOL`; parallel `cargo test` green ×3 | `r20-6g`; `c64b6ae` |

**Residual honesty notes.** The notification-drain wake and the
commit-window rechecks are source-verified + host-model tested; the
two-CPU interleavings they close are not forceable in the harness.
`SYS_ERR_OBJECT_DESTROYED` is new public ABI (approved). The
`RUST_MIN_STACK=8MiB` host requirement and the external
`--manifest-path` invocation are documented in the harness header.

## Phase 20.8 — NF-C1-1 disposition (external C1 re-review)

Finding `NF-C1-1` (REVIEW-EXTERNAL-PHASE20-C1-2026-09-12 §4, unclosed
slice of F-20-8): `try_deposit_received_caps` installed derived caps
into the receiver's CSpace **before** `commit_pending_ipc` /
`commit_reply_link`; a peer expiring in the deposit→commit window made
the commit refuse while the caps stayed — orphaned authority.

| Finding | Disposition | Evidence |
|---|---|---|
| NF-C1-1 cap-deposit orphan | CLOSED — structural atomicity: `CapabilitySpace::ipc_deposit_and_commit` runs recheck → `plan` → `deposit_ipc_caps_transactional` → `commit` inside ONE combined hold (ratified `CAP_SPACE → THREADS[peer]`); the timeout path takes the same peer lock, so the window is closed by construction. Deposit hardened to true all-or-nothing (mid-loop CDT alloc failure revokes the prepared prefix). All 8 sites converted (SYS_SEND, SYS_CALL both arms, SYS_RECV, SYS_REPLY_RECV tx-frame + chained + both Received arms); `try_deposit_received_caps` removed | `r20_nf_c1_1` host (6 tests, mutation-verified: recheck-disabled mutant → 2 FAIL); `[C1-1]` TCG -smp 2 (real cap deposit + refused/failed-deposit paths) |

**Honesty note.** The seam models expiry as a peer state the combined
hold refuses; a timeout interleaving *inside* the hold cannot exist —
timeout mutates the peer under the same `THREADS[peer]` lock. The
direct-copy arms keep their saved-frame write inside the hold (it is
their commit); `copy_to_user_in_vspace` is lock-free, so no order
violation is introduced.

## 42.6 refresh row (2026-09-23, PLAN-PHASE42 42.6 — status text only)

Re-derived at HEAD `9495733d`: the 14-invariant table stands unchanged
— the gate audit's §4 cross-check (R0_14_GATE_AUDIT.md) carried every
row's asserting pin series or its lacuna verbatim into the 1.0 record:
CAP-001/002/003, IPC-001/002/003, SCHED-001/002, MM-001/002
evidence-backed; VIRT-001/002 model-only (K-carried); DMA-001
evidence-backed-under-emulation; DMA-002 mechanism-exercised /
system-property K-carried. Host suite at this HEAD: **2980 passed /
0 failed / 19 ignored + 19 doctests** (re-derived this lane). Counts
re-derived machine-side under the stated convention: **248 .rs /
140,584 LoC / 556 lexical unsafe / 132 `asm!`** — zero drift from the
42.2 statement. No invariant gained or lost evidence this phase; the
lacunae column stands verbatim (the named bounds are the boundary
doc's gated cells; the phase-history row stays `pending-signoff`
until 42-rev).

## a-i1-corr recount row (2026-09-23 — re-derived post-a-i1-corr)

Counts re-derived machine-side under the stated convention: **248 .rs /
140,636 LoC / 556 lexical unsafe / 132 `asm!`** — +52 LoC vs the 42.2
statement's figure, the a-i1-corr kernel/src delta (`cap/space.rs` +27,
`sched/scheduler.rs` +10, `syscall/mod.rs` +15; the audit-init-1
corrective's unbind-all sweep, dying-target bind guard, and
plural-capture buffer). No `unsafe`/`asm!` delta; no invariant gained
or lost evidence this lane.

## i1-corr2 recount row (2026-09-23 — re-derived post-i1-corr2)

Counts re-derived machine-side under the stated convention: **248 .rs /
140,679 LoC / 556 lexical unsafe / 132 `asm!`** — +43 LoC vs the a-i1-corr figure, the i1-corr2 kernel/src delta
(`sched/scheduler.rs` +35, `syscall/mod.rs` +8; the i-rev-1
corrective's `was_dying || pending_exit_recorded` conditional
restore, pending-exit release on erase, the pending-record reader,
and in-hold tid re-verify). No `unsafe`/`asm!` delta; no invariant
gained or lost evidence this lane.

## i2-corr recount row (2026-09-23 — re-derived post-i2-corr)

Counts re-derived machine-side under the stated convention: **248 .rs /
140,766 LoC / 556 lexical unsafe / 132 `asm!`** — +48 LoC vs the
i1-corr2 figure, the i2-corr kernel/src delta (`sched/scheduler.rs`
+41, `syscall/mod.rs` +7; the i-rev-2 corrective's committed-flag
discipline — `mark_dying_commit_pending_exit`, the
`pending_exit_committed` reader, the `(idx, vspace, committed)`
triple rows). No `unsafe`/`asm!` delta; no invariant gained or lost
evidence this lane.

## a-cap-corr recount row (2026-09-23 — re-derived post-a-cap-corr)

Counts re-derived machine-side under the stated convention: **248 .rs /
140,860 LoC / 556 lexical unsafe / 132 `asm!`** — +94 LoC vs the
i2-corr figure, the a-cap-corr kernel/src delta (`cap/space.rs` +60,
`syscall/helpers.rs` +31, `cap/untyped.rs` +3; the audit-cap-1
corrective's owner-or-REVOKE share gate on both gmem doors, the
per-type `narrow_reply_caps` mask, and the notes sweep). No
`unsafe`/`asm!` delta; no invariant gained or lost evidence this lane.

## a-sch-corr recount row (2026-09-23 — re-derived post-a-sch-corr)

Counts re-derived machine-side under the stated convention: **248 .rs /
141,373 LoC / 556 lexical unsafe / 132 `asm!`** — +513 LoC vs the
a-sch-corr-merge figure, the a-sch-corr kernel/src delta (`ipc/endpoint.rs`
+189, `sched/scheduler.rs` +116, `cap/space.rs` +95,
`ipc/notification.rs` +63, `sched/tcb.rs` +31, `syscall/mod.rs` +12,
`syscall/abi.rs` +7; the audit-sched-1 corrective's recorded-insert-level
reprio fix, identity-bound wait links + stale-link delivery refusal,
and the disposition sweep). No `unsafe`/`asm!` delta; no invariant
gained or lost evidence this lane.


### a-sch-corr-merge recount row (2026-09-23 — re-derived post-merge)

The a-sch-corr lane's own figure (141,373) carried +137 by the
cap-r1-corr merge (`9bd07e0d`: `cap/space.rs` +186, `syscall/helpers.rs`
−55, `syscall/mod.rs` +6 — the reply-narrowing moved into the deposit +
`free_frame_object` mirrored): **248 .rs / 141,510 LoC / 556 lexical
unsafe / 132 `asm!`** re-derived under the stated convention. No
`unsafe`/`asm!` delta.

## a-mem-corr recount row (2026-09-23 — re-derived post-a-mem-corr)

Counts re-derived machine-side under the stated convention: **248 .rs /
141,883 LoC / 557 lexical unsafe / 132 `asm!`** — +373 LoC vs the
a-sch-corr-merge figure, the a-mem-corr kernel/src delta (`mm/` +231:
`vmm.rs` +158, `usercopy.rs` +38, `pmm.rs` +19, `mod.rs` +10,
`address.rs` +6; `syscall/` +116: `mod.rs` +108, `helpers.rs` +8;
`cap/space.rs` +11; `component/consumer.rs` +8; `loader/mod.rs` +7;
the audit-mem-1 corrective's door gates + `unmap_page_expect`, the
leaf-flagged direct-map copy, `DetectorOffline`, the tombstone-first
destroy, the spawn-time + roottask VSpace registrations, and the
running-root exemptions). +1 unsafe (`unmap_page_expect`'s
`unsafe {}` walk block — the first recount-row unsafe delta); no
`asm!` delta; no invariant gained or lost evidence this lane.

## sch-r1-corr recount row (2026-09-23 — re-derived post-sch-r1-corr)

Counts re-derived machine-side under the stated convention: **248 .rs /
142,179 LoC / 557 lexical unsafe / 132 `asm!`** — +296 LoC vs the
a-mem-corr-merge figure, the sch-r1-corr kernel/src delta (`ipc/`
+216: `endpoint.rs` +147, `notification.rs` +69; `sched/` +46:
`scheduler.rs` +33, `tcb.rs` +11, `mod.rs` +2;
`arch/x86_64/interrupts.rs` +23; `cap/space.rs` +11; the sch-rev-1
corrective's append-side cursor identity gates + refuse-and-scan
anchors, pi-order skip-not-stop, fault-forward commit routing,
committed-state cancel gates, and the wait-instance `ipc_block_seq`
purge tuples). No `unsafe`/`asm!` delta; no invariant gained or lost
evidence this lane.

## a-virt-corr recount row (2026-09-23 — re-derived post-a-virt-corr)

Counts re-derived machine-side under the stated convention: **248 .rs /
142,250 LoC / 557 lexical unsafe / 132 `asm!`** — +367 LoC vs the
a-mem-corr-merge figure, the a-virt-corr kernel/src delta
(`syscall/` +124: `mod.rs` +124; `iommu/` +47: `mod.rs` +47;
`virtio/` +196: `transport.rs` +63, `handoff.rs` +58,
`queue/packed/chain.rs` +60, `queue/ring.rs` +7, `queue/chain.rs` +4,
`boot_selftest.rs` +4, `mod.rs` ±0 — the audit-virt-1 corrective's
F-VIRT-1-1..8 fixes + note dispositions). No `unsafe`/`asm!` delta; no invariant gained or
lost evidence this lane.

## Recount — a-virt-corr merge (`corr/virt-1`)

Re-derived under the stated convention after merging `corr/virt-1`:
**248 .rs / 142,546 LoC / 557 lexical unsafe / 132 `asm!`** — +663 LoC
vs the a-mem-corr-merge figure (the sch-r1-corr +296 and a-virt-corr
+367 deltas); unsafe and `asm!` unchanged.

## mem-r1-corr recount row (2026-09-23 — re-derived post-mem-r1-corr)

Counts re-derived machine-side under the stated convention: **248 .rs /
142,408 LoC / 557 lexical unsafe / 132 `asm!`** — +525 LoC vs the
a-mem-corr figure, the mem-r1-corr kernel/src delta (`mm/` +231:
`vmm.rs` +166, `pmm.rs` +62, `usercopy.rs` +3; `syscall/` +93:
`mod.rs` +65, `helpers.rs` +28; `arch/` +90: `vmx.rs` +48,
`svm.rs` +42; `sched/` +45: `scheduler.rs` +35, `tcb.rs` +10;
`cap/space.rs` +20; `component/consumer.rs` +15; `loader/mod.rs` +3;
the mem-rev-1 corrective's incarnation/generation plumbing,
CAP_SPACE-held consult+walk doors, DetectorOffline parked-free
degrade, and honored frees). No `unsafe`/`asm!` delta; no
invariant gained or lost evidence this lane.

## Recount — mem-r1-corr merge (`corr/mem-r1`)

Re-derived under the stated convention after merging `corr/mem-r1` onto
the a-virt-corr tree: **248 .rs / 143,071 LoC / 557 lexical unsafe /
132 `asm!`** — +525 LoC vs the a-virt-corr-merge figure; unsafe and
`asm!` unchanged.

## a-arch-corr recount tail (2026-09-23 — re-derived post-a-arch-corr)

Re-derived under the same lexical convention: `kernel/src` = **248 .rs /
142,690 LoC / 558 unsafe / 133 `asm!`** — +144 LoC net vs the
a-virt-corr-merge recount, the a-arch-corr kernel/src delta
(`arch/x86_64/`: `smp.rs` +10 (AP init reordered TSS→GDT→syscall on
both paths), `context.rs` +15 (`set_ts` re-arm), `interrupts.rs` +24
(all-slot usercopy scan + Faulted park arm), `ioapic.rs` +21
(`IOAPIC_LOCK` + `without_interrupts` wraps), `svm.rs` +5 (CLGI),
`timer.rs` −1 (phantom IRQ1 deleted); `sched/scheduler.rs` +37
(same-CPU FPU guard + execute_switch flush); `mm/usercopy.rs` +39
(per-level U/S + leaf WRITABLE window consult)). +1 unsafe +
1 `asm!` — `context::set_ts`'s block (the audit-arch-1 corrective's
F-ARCH-1-1..9 fixes). No component added or removed.

## Recount — a-arch-corr merge (`corr/arch-1`)

Re-derived under the stated convention after merging `corr/arch-1` onto
the mem-r1-corr tree: **248 .rs / 143,215 LoC / 558 lexical unsafe /
133 `asm!`** — +144 LoC net, +1 unsafe +1 `asm!` (`context::set_ts`).

## virt-r1-corr recount row (2026-09-23 — re-derived post-virt-r1-corr)

Counts re-derived machine-side under the stated convention: **248 .rs /
143,233 LoC / 557 unsafe / 132 `asm!`** — +162 LoC vs the
mem-r1-corr-merge figure, the virt-r1-corr kernel/src delta
(`syscall/` +132: `mod.rs` +132 — the SETUP_QUEUE CAP_SPACE
umbrella, the armed-record retire on the post-enable unwind legs,
the different-queue arm refusal, the NOTIFY armed-record gate, and
the typed `!pci-program`/`common_cfg`-absent refusals; `iommu/` +27:
`mod.rs` +27 — the per-IOVA extent walk + the F-VIRT-REV-1-8
narrowness note; `virtio/` +3: `boot_selftest.rs` +3 — the claim
grant's honest tail). No `unsafe`/`asm!` delta; no invariant gained
or lost evidence this lane.

## Recount — virt-r1-corr merge (`corr/virt-r1`)

Re-derived under the stated convention after merging `corr/virt-r1` onto
the a-arch-corr tree: **248 .rs / 143,377 LoC / 558 lexical unsafe /
133 `asm!`** — +162 LoC net vs the a-arch-corr-merge figure; unsafe and
`asm!` unchanged.

## arch-r1-corr recount row (2026-09-23 — re-derived post-arch-r1-corr)

Re-derived under the stated convention on the `corr/arch-r1` own-tree:
**248 .rs / 143,516 LoC / 559 lexical unsafe / 133 `asm!`** — +139
LoC net vs the virt-r1-corr-merge figure (`arch/` +120: `interrupts`
+82 — the six newly-wired ring-3 doors + kernel-only comments;
`syscall` +32 — the two fastpath owner-flush mirrors; `ioapic` +4 —
file-private regsel primitives + doc; `context` +2 — the honest
`set_ts` options; `sched/` +19: `scheduler` +19 — the delete-time
all-queue `fpu_owner` sweep + claim-precision comment); +2 unsafe
(the two fastpath `unsafe {}` `fpu_save` mirrors, arch
`x86_64/syscall` 10→12); `asm!` unchanged.

## a-boot-corr recount tail (2026-09-23 — re-derived post-a-boot-corr-merge)

Re-derived under the same lexical convention at the merge tree: `kernel/src` = **248 .rs /
143,725 LoC / 559 unsafe / 133 `asm!`** — +209 LoC net over the
arch-r1-corr-merge recount (the lane cut pre-arch-r1-corr at 143,424/557;
merged truth recomputed mechanically), the a-boot-corr kernel/src delta (`mm/`:
`pmm.rs` +114 (F-BOOT-1-3 window gate + two-phase Usable import),
`vmm.rs` +19 (phys_to_ptr derefs + direct-map extent publication),
`mod.rs` +36 (`finalize_identity_teardown` + fail-closed verify),
`address.rs` +6 (`IDENTITY_WINDOW_TOP`); `acpi/mod.rs` +10
(`phys_slice` extent bound); `framebuffer.rs` +18 (contract assert +
`checked_add`); `main.rs` +6 (the finalize call)). −1 unsafe — the two
step-4.5 teardown unsafe blocks folded into one inside
`finalize_identity_teardown`; `asm!` unchanged (the CR3-reload pair
moved with the teardown). No component added or removed.

## a-ulib-corr recount row (2026-09-23 — re-derived post-a-ulib-corr)

Counts re-derived machine-side under the stated convention at the merge
tree: **248 .rs / 143,970 LoC / 560 unsafe / 133 `asm!`** — +245 LoC net
over the a-boot-corr-merge figure (the lane cut pre-boot-merge at
143,622/559 — merged truth recomputed mechanically), the a-ulib-corr kernel/src delta
(`syscall/` +245: `mod.rs` +245 — the F-ULIB-1-1 badge-provenance
arms, the two former rax-only arms grown into full
`write_recv_output` copyouts, the chained-block wake's pending
consume, and the reply leg's deliverable narrowing + r14 struct
report). +1 unsafe — the reply-leg plan closure's `unsafe {}`
frame read; no `asm!` delta; no invariant gained or lost evidence
this lane.

## a-comp-corr recount row (2026-09-23 — re-derived post-a-comp-corr)

Re-derived under the stated convention at the merge tree:
**248 .rs / 144,096 LoC / 559 lexical unsafe / 133 `asm!`** — +126
LoC net over the a-ulib-corr-merge figure (the lane cut pre-ulib-merge
at 143,642 — merged truth recomputed mechanically); the a-comp-corr kernel/src delta (`component/` +109: `consumer`
+109 — the spawn-internal unwind helper + its five rewired failure
arms + the caller-side generation re-derivation + the F-16 vacuity
doc; `platform/` +17: `broker` +11 — the symmetric
`attachment_issued`/`attachment_domain` clear-and-restore pair,
`ownership` +6 — the named `CAP_SPACE → PHASE2_BROKER →
CLAIM_TABLES` lock edge); unsafe and `asm!` unchanged.


## boot-r1-corr recount row (2026-09-23 — re-derived post-boot-r1-corr)

Re-derived under the stated convention at the lane tree:
**248 .rs / 144,099 LoC / 559 lexical unsafe / 133 `asm!`** — +3
LoC net over the a-comp-corr-merge figure; the boot-r1-corr
kernel/src delta (`framebuffer` +3 — the F-BOOT-REV-1-1 checked-mul
mirror bound; the loader-side checked chain + the u32-geometry gate
live in `bootloader/src`, outside this `kernel/src` tally); unsafe
and `asm!` unchanged. No invariant gained or lost
evidence this lane.


## comp-r1-corr recount row (2026-09-23 — re-derived post-comp-r1-corr)

Re-derived under the stated convention at the lane tree:
**248 .rs / 144,149 LoC / 559 lexical unsafe / 133 `asm!`** — +50
LoC net over the boot-r1-corr figure; the comp-r1-corr kernel/src
delta (`component/` +31: `consumer` +31 — the shared
`teardown_booted_component`/`rollback_spawned` extraction + the two
`set.components.push` failure arms routed through it;
`platform/` +19: `broker` +17 — the `attachment_epoch` retire
beside the provision dissolve + the `previous_epoch` save/restore +
the four-door field docs, `broker/authority` +2 — the four-door
`DeviceAttachmentToken` contract doc); unsafe and `asm!` unchanged.
No invariant gained or lost evidence this lane.

## ulib-r1-corr recount row (2026-09-23 — re-derived post-ulib-r1-corr)

Re-derived under the stated convention at the merged tree:
**248 .rs / 144,215 LoC / 558 lexical unsafe / 133 `asm!`** — +66
LoC net over the comp-r1-corr figure (the lane's own-tree row was
144,165 vs its pre-comp-r1-merge cut — merge-chronology renumbered); the ulib-r1-corr kernel/src
delta (`syscall/mod.rs` +66 net — the six grown `reply_recv` copyout
arms propagate `SYS_ERR_IPC_COPYOUT` on `write_recv_output` Err, the
chained arm's peer bookkeeping hoists before the copyout per the
sibling order, the provably-dead `tx_migrating` arm and its tuple leg
are deleted, the dead non-CALL reply arm's stale fields align to the
CALL twin with the `deliverable` narrowing collapsed to the uniform
r14 bound, and Site-A's endpoint-gone leg normalizes to `u64::MAX`);
−2 unsafe (the dead arm's raw-rax resume + Site-A's raw-rax
endpoint-gone leg retire — `mod` 37→35); `asm!` unchanged. No invariant gained or lost
evidence this lane.

## a-sys-corr recount row (2026-09-23 — re-derived post-a-sys-corr)

Re-derived under the stated convention at the lane tree:
**248 .rs / 144,330 LoC / 558 lexical unsafe / 133 `asm!`** — +115
LoC net over the ulib-r1-corr figure; the a-sys-corr kernel/src
delta (`syscall/mod.rs` +108 — the F-SYS-1-3 `try_from` door decodes
+ RETYPE's size_bits join, the F-SYS-1-2 r14=0 delivery writes, the
F-SYS-1-4 READ_ISR typed refusal, the F-SYS-1-5 Option occupancy
record, and their comments; `sched/scheduler.rs` +3 — the flattened
rebuild loop; `sched/tcb.rs` +2 — the Option-typed field;
`cap/space.rs` +2 — the Option return type); unsafe and `asm!`
unchanged. No invariant gained or lost
evidence this lane.


## a-ipc-corr recount row (2026-09-23 — re-derived post-a-ipc-corr)

Re-derived under the stated convention at the merged tree:
**248 .rs / 144,751 LoC / 559 lexical unsafe / 133 `asm!`** — +421
LoC net, +1 unsafe over the a-sys-corr figure (the lane's own-tree
row was 144,512/561 vs its pre-sys-merge cut — merge-chronology
renumbered); the a-ipc-corr kernel/src
delta (`syscall/` +122: `mod` +122 — the F-IPC-1-2
`pending_send_error` consume on all eight SYS_CALL resume legs +
the F-IPC-1-11 non-CALL reply refuse + the F-IPC-1-12
migrating-client `push_send_front` restore; `arch/` +94:
`x86_64/syscall` +82 — the F-IPC-1-3/-1-4/-1-6 fastpath
chained-arm semantics + the F-IPC-1-5 delivery clears,
`x86_64/interrupts` +12 — the F-IPC-1-7 queued fault-forward
unlink + the F-IPC-1-13 badge provenance doc; `sched/` +86:
`scheduler` +86 — the F-IPC-1-1 suspend-window refusal +
post-hold unlink + `fault_reply_thread` parity + the
F-IPC-1-8/-1-10 cancel-flag clears; `ipc/` +61: `endpoint` +45 +
`notification` +16 — the F-IPC-1-9 gated head advances + the
Suspended/cancelled waiter refusals); +1 unsafe (the reply-leg
door's `unsafe {}` frame read inside the gen+state hold,
`syscall/` 48→49); `asm!` unchanged. The I-* invariant table
gains no new evidence rows; the suspend-window leg's queue
discipline is recorded in the audit's disposition.


## ipc-r1-corr recount row (2026-09-23 — re-derived post-ipc-r1-corr)

Re-derived under the stated convention at the lane tree:
**248 .rs / 144,763 LoC / 559 lexical unsafe / 133 `asm!`** — +12
LoC net, +0 unsafe over the a-ipc-corr figure; the ipc-r1-corr
kernel/src delta is `arch/x86_64/syscall` +12 (the F-IPC-REV-1-1
fastpath chained-pick `gen + state == BlockedOnSend` revalidation
— a safe-code `.filter` arm beside the existing callsite, mirroring
the slowpath's mod.rs:4189 gate — plus its bound comment); `asm!`
unchanged. The I-* invariant table gains no new evidence rows; the
fastpath/slowpath consume-parity discipline the row belongs to is
recorded in REV-IPC-1's disposition.


## a-vmm-corr recount row (2026-09-23 — re-derived post-a-vmm-corr)

Re-derived under the stated convention at the lane tree:
**248 .rs / 145,088 LoC / 564 lexical unsafe / 133 `asm!`** — +325
LoC net, +5 unsafe over the a-ipc-corr figure; the a-vmm-corr
kernel/src delta (`vm.rs` +105/+1 — the F-VMM-1-1
`GUEST_PHYS_LIMIT` helpers + record-layer bound, the F-VMM-1-3
typed unwind residue, the F-VMM-1-4 cpu belt, the F-VMM-1-5 pause
fold (+1 `unsafe` for the `pause_consumed` snapshot read);
`cap/space.rs` +42/+3 — the four door bounds + the all-latch
inject rewrite (+3 `unsafe` for the raw-ptr latch acquisition +
held-guard deref, `cap/` 9→12); `syscall/mod.rs` +13/+0 — the
cpu_index >= 64 typed refusal (`syscall/` `mod` 37→36 net);
`arch/x86_64/svm.rs` +102/+1 — the walker belts + PS-leaf descent
refusal + live-slot refusal + lapic base probe (+1 `unsafe` for
`unsafe { read_msr }`, `arch/` 281→282) + SAFETY docs + the
owned-bits MISC r-m-w; `arch/x86_64/vmx.rs` +63/+0 — the
compile-verified twin); `asm!` unchanged.


## a-tcb-corr recount row (2026-09-23 — re-derived post-a-tcb-corr)

Re-derived under the stated convention at the lane tree:
**248 .rs / 145,580 LoC / 564 lexical unsafe / 133 `asm!`** — +492
LoC net, +0 unsafe over the a-vmm-corr figure; the a-tcb-corr
kernel/src delta (`sched/scheduler` +298/+0 — the F-TCB-1-1
drain revalidation tuple's `generation` + `!dying` +
`affinity_mask` consults and `message.generation` stamp, the
F-TCB-1-2 configure-state gates, the F-TCB-1-3 `dying` typed
refusals on start/resume/unblock/rollback + `pick_next_inner`'s
`!dying` leg + the twelve `expected_generation` entry-point
guards, the F-TCB-1-5 committed-exit refusal family +
`delete_thread_reaping`/`delete_thread_impl` plumbing;
`sched/placement` +8 — `MigrationMessage.generation`;
`sched/mod` +0 + `sched/pi_selftest` +0 — the
`delete_thread(.., None)` callers; `cap/space` +44 — the
F-TCB-1-4 `bound_thread: Option<(usize, u64)>` record +
projectors + generation-exact unbind + reclaim's gen-exact
arm; `syscall/mod` +117 — the door-level generation plumbing
and in-hold re-verifies; `syscall/helpers` +25 — the
bound-idx + `thread_cspace_root_handle` generation guards);
`asm!` unchanged.

## a-cnode-corr recount row (2026-09-23 — re-derived post-a-cnode-corr)

Re-derived under the stated convention at the lane tree:
**248 .rs / 145,828 LoC / 564 lexical unsafe / 133 `asm!`** — +248
LoC net, +0 unsafe over the a-vmm-corr figure; the a-cnode-corr
kernel/src delta is entirely `cap/` (+248: `cdt` +39 — the
F-CNODE-1-2 generation-preserving `init` + F-CNODE-1-6 truncation
logs + F-CNODE-1-11 link clears + INVARIANT/doc arms; `space` +184
— the F-CNODE-1-1 derive-under-untyped `source_edge` plumbing +
`retype_alloc` extraction + the F-CNODE-1-3 `pre_watermark`/
`abort_retype`/`clear_registry_object` unwind + the F-CNODE-1-9
move liveness gates + the F-CNODE-1-4 fb floor-log2 + the
F-CNODE-1-12 terminal refusal + the F-CNODE-1-13 orphan flags +
the `test_untyped_cap_edge` seam; `cnode` +12 — the F-CNODE-1-10
merge bound + F-CNODE-1-7 typed `Result` insert; `untyped` +9 —
the page-floor `AlignmentError`; `capability` +4 — the F-CNODE-1-8
badge mask); `asm!` unchanged.

## cnode-r1-corr recount row (2026-09-23 — re-derived post-cnode-r1-corr)

Re-derived under the stated convention at the lane tree:
**248 .rs / 145,847 LoC / 564 lexical unsafe / 133 `asm!`** — +19
LoC net, +0 unsafe over the merged 145,828 figure; the cnode-r1-corr
kernel/src delta is entirely `cap/space` (+19 — the F-CNODE-1-5
documented-dead comment landed at the three registry twins:
`alloc_object`/`alloc_dma_domain` ×5-line markers +
`test_materialize_object::place`'s ×9 variant naming its different
deadness proof — comment-only, zero code delta); `asm!` unchanged.

## tcb-r1-corr recount row (2026-09-23 — re-derived post-tcb-r1-corr)

Re-derived under the stated convention at the lane tree:
**248 .rs / 145,933 LoC / 564 lexical unsafe / 133 `asm!`** — +105
LoC net, +0 unsafe +0 `asm!` over the merged 145,828 figure (cnode-r1 +19 then tcb-r1-corr +86); the
tcb-r1-corr kernel/src delta is entirely `sched/scheduler` (+86:
the F-TCB-REV-1-1 demote-arm `dying` consult — a marked current
parks `Inactive` and never re-enters `Ready` — + the
F-TCB-REV-1-2 `expected_generation` plumbing hoisted into the
mutation holds: `begin_remote_migration` gains the parameter and
the in-hold re-check, `set_affinity`'s three mutation holds gain
the re-check, and the demote-path `Some(incumbent_gen)`/steal
`Some(stolen_gen)` captures + the SAFETY comment blocks).

## a-iommu-corr recount row (2026-09-23 — re-derived post-a-iommu-corr)

Re-derived under the stated convention at the lane tree:
**248 .rs / 146,422 LoC / 570 lexical unsafe / 135 `asm!`** — +489
LoC net, +6 unsafe, +2 `asm!` over the a-cnode-corr/audit-merge
figure (145,933 / 564 / 133); the a-iommu-corr kernel/src delta is
the F-IOMMU-1-* fixes: `iommu/mod` +199 net (the F-1-4
`AlreadyMapped` consult + F-1-5 staged alloc-block + F-1-8 internal
IRTE unwind helpers + F-1-13 drain-by-record + F-1-16 bounded
quiesce + F-1-9 single-hold armed + `hardware_programmed` removal);
`iommu/intel_vtd` +97 (F-1-7 `slpt_leaf_existing` + F-1-1 total
unwind + F-1-11 QI bound + F-1-14 usable-RAM gate + F-1-15 invlpg);
`iommu/amd_vi` +103 (F-1-7 `page_table_leaf_existing` + F-1-1 twin
unwind + F-1-2 Option-did flush + A-6 device-id bound + F-1-15
invlpg); `iommu/intel_encoding` +12 (F-1-6 u16 NFR + A-4 bounded
`slpt_index`); `iommu/fault` +8 (u16 `drain_order`);
`iommu/selftest` +10 (A-5 unconditional free); `acpi/ivrs` +33
(F-1-12 variable-stride); `acpi/dmar` +8 (F-1-14 RMRR reserved
refuse); `cap/space` +19 (F-1-3 DID-bound refusal); +6 lexical
unsafe (the two `*_existing` unsafe fns + their deref blocks +
`invlpg` `unsafe {}` blocks); +2 `asm!` (the two `invlpg` sites —
`rg -o` occurrence count 136 vs the audit's line-count method 135).

## iommu-r1-corr recount row (2026-09-24 — re-derived post-iommu-r1-corr)

Re-derived under the stated convention at the lane tree:
**248 .rs / 146,488 LoC / 570 lexical unsafe / 135 `asm!`** — +66
LoC net, +0 unsafe, +0 `asm!` over the REV-IOMMU-1 merge figure
(146,422 / 570 / 135); the iommu-r1-corr kernel/src delta is the
F-IOMMU-REV-1-* discharge: `iommu/mod` +55 (the F-REV-1-3 typed
`aw resolve` belt log + `alloc-block` residue logs, and the
F-REV-1-1 `preserve_irte` unwind plumbing + doc scope) and
`iommu/intel_vtd` +11 (the `preserve_irte` parameter, the
`if !preserve_irte` IRTE-leg gate, and the doc note).

## a-lo-corr recount row (2026-09-24 — re-derived post-a-lo-corr)

Re-derived under the stated convention at the lane tree:
**246 .rs / 146,500 LoC / 570 lexical unsafe / 135 `asm!`** — +78
LoC net, +0 unsafe, +0 `asm!` over the a-iommu-corr figure
(146,422 / 570 / 135); the a-lo-corr kernel/src delta is the
F-LO-1-1..10 fixes + the dead-module deletion: `loader/elf` +116
(the `USER_CANONICAL_TOP`-derived bound + whole-phdr-extent
checked-arith + `Option` mint + reserved-window exclusion +
span/capacity/class gates), `loader/mod` +21 (hoisted window
consts + `initramfs_size` threading), `loader/inventory` +6
(checked_add), `mm/vmm` +16 (USER-kernel-half belt ×2 + telemetry
const alias), `syscall/abi` +3 (mechanical alias),
`component/consumer` +4 (module-root consts), `main` −1
(`mod object;`), `object/` −153 (the dead module deleted —
F-LO-1-9, file count 248 → 246); all gates are
`forbid(unsafe_code)`-rooted safe code (+0 lexical unsafe, +0
`asm!`).

## a-pci-corr recount row (2026-09-24 — re-derived post-a-pci-corr)

Re-derived under the stated convention at the lane tree:
**246 .rs / 146,573 LoC / 570 lexical unsafe / 135 `asm!`** — +73
LoC net, +0 unsafe, +0 `asm!` over the a-lo-corr figure
(146,500 / 570 / 135); the a-pci-corr kernel/src delta is the
F-PCI-1-1..5 discharge: `pci/capchain` +20 (F-PCI-1-1's
`EXT_CAP_VISITED_LEN` — the 1024-entry visited bitmap spanning
`pointer/4` over `0x100..=0xFFC` — and F-PCI-1-2's shared
`status_declares_cap_list`/`standard_cap_link_valid` gate
helpers), `pci/ecam` +9 (F-PCI-1-2's door-side Status read +
shared gate calls), `acpi/mcfg` +14 (F-PCI-1-3's typed
`InvalidMcfg` (segment, bus-range) overlap refuse), `acpi/dmar`
+16 (F-PCI-1-5's scope-envelope gates — reserved bytes +2/+3,
odd-length half-pair refuse, dev/fn `PciBdf`-domain bound),
`main` +14 (F-PCI-1-4's per-slot `armed[index]`/`rom_armed`
verdicts replacing the OR-fold); all arms are
`forbid(unsafe_code)`-rooted safe code (+0 lexical unsafe, +0
`asm!`).

## a-plat-corr recount row (2026-09-24 — re-derived post-a-plat-corr)

Re-derived under the stated convention at the lane tree:
**246 .rs / 146,647 LoC / 570 lexical unsafe / 135 `asm!`** — +74
LoC net, +0 unsafe, +0 `asm!` over the a-pci-corr figure
(146,573 / 570 / 135); the a-plat-corr kernel/src delta is the
F-PLAT-1-1..5 discharge: `platform/device_tree` +34 (F-PLAT-1-2's
`interrupt_source_synthetic` field + accessor +
`with_synthetic_interrupt_source` builder — the synthetic-marker
mechanism), `platform/wiring` +17 (F-PLAT-1-4's
`topology.cpus.len() > 64` refuse + unified `[..cpu_count]`
dedup window ×2 cfg twins + A-PLAT-1-2's reset-inside-guard
reorder), `platform/iommu_wiring` +8 (F-PLAT-1-2's join mark +
`isa_line_declared` exclusion + F-PLAT-1-3's `Ok(newly)`/
`usize::from` arm), `platform/adapters/acpi_pci_dma` +5
(F-PLAT-1-1's `u16::try_from` → `InvalidIortPciSegment` port),
`platform/broker` +5 (F-PLAT-1-2's `deliver_irq` synthetic gate +
A-PLAT-1-5's bump-before-clear ordering), `cap/space` +5
(F-PLAT-1-2's `declares_msi` synthetic-primary exclusion); all
arms are `forbid(unsafe_code)`-rooted safe code (+0 lexical
unsafe, +0 `asm!`).

## pci-r1-corr recount row (2026-09-24 — re-derived post-pci-r1-corr)

Re-derived under the stated convention at the lane tree:
**246 .rs / 146,596 LoC / 570 lexical unsafe / 135 `asm!`** — +23
LoC net, +0 unsafe, +0 `asm!` over the a-pci-corr figure
(146,573 / 570 / 135); the pci-r1-corr kernel/src delta is the
F-PCI-REV-1-1..2 discharge: `acpi/dmar` +12 (F-PCI-REV-1-1's
scope-type arm — the dev/fn `PciBdf`-domain hop gate moved INSIDE
the `matches!(scope_type, ENDPOINT | BRIDGE)` arm so
unknown/future scope types keep the record and skip path
interpretation, matching both richer adapters), `platform/
iommu_wiring` +11 (F-PCI-REV-1-2's pair-level refusal — the
64-bit BAR decode now requires BOTH dwords probed;
`lo == 0 || masks[i + 1] == 0` refuses the pair via `None` →
`BarUnsized`, never a fabricated extent); all arms are
`forbid(unsafe_code)`-rooted safe code (+0 lexical unsafe, +0
`asm!`).

## pci-r1-corr merged truth (post-merge re-derive — 42.6 gate)

Re-derived at merged tip: **246 .rs / 146,670 LoC / 570 lexical
unsafe / 135 `asm!`** — the pci-r1-corr row's +23 applied over the
interleaved a-plat-corr merge (146,573 -> 146,647 -> 146,670);
+0 unsafe, +0 `asm!`.

## plat-wire-1 merged truth (post-merge re-derive — 42.6 gate)

Re-derived at merged tip: **246 .rs / 147,380 LoC / 570 lexical
unsafe / 135 `asm!`** — the plat-wire-1 row's +710 applied over the
pci-r1-corr merge (146,573 -> 146,647 -> 146,670 -> 147,380);
+0 unsafe, +0 `asm!`. All additions are `forbid(unsafe_code)`-rooted
safe code: the ECAM standard-list cap-header walk (`pci/ecam`,
`pci/capchain`, `pci/device`), the evidence-carrying
`DeclaredInterruptSource` + `PciMsiCapabilityEvidence` surface
(`platform/device_tree`), the sibling `author_endpoint_msi` join pass
(`platform/iommu_wiring`, `platform/wiring`), the door's
evidence-consuming `declares_msi` gate (`cap/space`), the published
non-ISA count's synthetic filter (`loader/inventory_fill`), the two
selftest fabricated-primary markings (`virtio/boot_selftest`), and
the `P-WIRE-MSI` journal + collector (`main`).

## plat-wire-1 merged truth (post-merge re-derive — 42.6 gate)

Re-derived at merged tip: **246 .rs / 147,380 LoC / 570 lexical
unsafe / 135 `asm!`** — the plat-wire-1 real-capability-evidence
wiring (+710 kernel/src: record-layer MSI evidence fields, the
author_endpoint_msi join pass, DeclaredInterruptSource witness,
declares_msi evidence arms); +0 unsafe, +0 `asm!`.

## plat-wire-r1-corr recount row (2026-09-24 — re-derived post-plat-wire-r1-corr)

Re-derived under the stated convention at the lane tree:
**246 .rs / 147,471 LoC / 570 lexical unsafe / 135 `asm!`** — +91
LoC net, +0 unsafe, +0 `asm!` over the plat-wire-1 merged figure
(147,380 / 570 / 135); the plat-wire-r1-corr kernel/src delta is
the F-PLAT-WIRE-REV-1-1..4 discharge: `platform/device_tree` +67
(F-1's `list_malformed` carrier on `PciMsiCapabilityEvidence` + the
sticky merge union + the merge-only `author_msi_capability` stamp
door; F-2's merge-before-mutate reorder on both author arms;
F-3's `record.as_pci() != Some(source_bdf)` binding inside
`msi_evidence_covers`), `platform/iommu_wiring` +13 (the
malformed arm now stamps its pre-break offsets through
`author_msi_capability` and returns `MalformedList` regardless of
what was observed), `cap/space` +11 (`declares_msi`'s evidence
arms refuse `list_malformed` wholesale + the record-bdf covers
binding); all arms are `forbid(unsafe_code)`-rooted safe code
(+0 lexical unsafe, +0 `asm!`).

## plat-wire-2 recount row (2026-09-24 — re-derived post-plat-wire-2)

Re-derived under the stated convention at the lane tree:
**246 .rs / 147,624 LoC / 570 lexical unsafe / 135 `asm!`** — +153
LoC net, +0 unsafe, +0 `asm!` over the plat-wire-r1-corr merged
figure (147,471 / 570 / 135); the plat-wire-2 kernel/src delta is
the wholesale MSI-evidence leg: `kernel/src/main` +97 (the
`collect_endpoint_msi_probes` wholesale tail — DMAR-scope probes
first for provenance, then every enumerated `PciDevice`,
`PciBdf::new`-gated, deduped by BDF, `MAX_MSI_PROBES`-bounded — and
the `[P-WIRE-MSI] probes=N graduated=M degraded=K` journal
summary), `platform/wiring` +41 (the `msi_author_bdfs` union —
DMAR scope order then the wholesale-only probe tail — consumed by
`author_endpoint_msi` inside `install_from_madt`, plus the
hints/journal docs), `platform/iommu_wiring` +14
(`MAX_MSI_VERDICTS` re-bounded to `MAX_MSI_PROBES +
MAX_IRQ_PROBES` so the union can never drop a verdict row, plus
the probe/author doc updates); all arms are
`forbid(unsafe_code)`-rooted or plain-iterator safe code (+0
lexical unsafe, +0 `asm!`).

## init-r1-corr recount row (2026-09-25 — re-derived post-init-r1-corr)

Re-derived under the stated convention at the lane tree:
**246 .rs / 147,854 LoC / 570 lexical unsafe / 135 `asm!`** — +27
LoC net, +0 unsafe, +0 `asm!` over the plat-wire-2 merged figure
(147,824 / 570 / 135); the init-r1-corr kernel/src delta is the
R-INIT-REV-1-1 census close-out on the crafted-BootInfo input
class: `mm/mod.rs` +11 (the `calculate_total_physical`
`region.start.checked_add(region.size)` + `max_addr.checked_add`
fail-closed refusals, the initrd/initramfs reserve-arm twins, and
the census doc comment), `mm/pmm.rs` +16 (the region-start and
reservation-end align round-ups plus `add_region`'s `start + size`
free-block-end sites — every operand reachable from crafted
BootInfo fields); all sites are plain safe code (+0 lexical
unsafe, +0 `asm!`).

## a-mm-corr recount row (2026-09-25 — re-derived post-a-mm-corr)

Re-derived under the stated convention at the lane tree:
**246 .rs / 148,125 LoC / 571 lexical unsafe / 135 `asm!`** — +271
LoC net, +1 unsafe, +0 `asm!` over the init-r1-corr merged figure
(147,854 / 570 / 135); the a-mm-corr kernel/src delta is the
audit-mm-1 corrective on the mm/vmm/pmm/tlb cluster:
`mm/vmm.rs` +135 (F-MM-1-1 affinity fold — `update_vspace_affinity`,
the `affinity` field, and every `CREATED_VSPACES.try_lock()` switch
call site deleted; `destroy_vspace` consults
`tlb::vspace_recorded_live`; F-MM-1-2 chunked MMIO installs closed
by `flush_kernel_mappings_batched`; F-MM-1-3 PDPT-PS refuse;
F-MM-1-4 telemetry `NO_EXECUTE`; F-MM-1-8
`reprotect_page_expect` single-hold; F-MM-1-9 gen-0 gate),
`mm/tlb.rs` +89 (`shared_kernel_shootdown_targets` +
`flush_kernel_mappings_batched`), `mm/tlb_targets.rs` +14,
`mm/usercopy.rs` +29 (F-MM-1-5 shared every-level U/S consult +
F-MM-1-10 check-then-copy contract docs), `syscall/mod.rs` +10
(F-MM-1-6 `FRAME_MAP_KNOWN_BITS` refusal + the single-hold
PROTECT door), `cap/space.rs` +2 (`pub(crate) MAX_MAPPINGS`),
`sched/scheduler.rs` -6, `arch/x86_64/syscall.rs` -2 (the
deleted try-lock switch sites); the reprotect expect's leaf walk
block is the +1 lexical unsafe (+1, +0 `asm!`).

## a-class-corr recount row (2026-09-25 — re-derived post-a-class-corr)

Re-derived under the stated convention at the lane tree:
**246 .rs / 148,166 LoC / 571 lexical unsafe / 135 `asm!`** — +41
LoC net, +0 unsafe, +0 `asm!` over the a-mm-corr figure
(148,125 / 571 / 135); the audit-class-1 corrective: `syscall/mod.rs`
+19, `cap/space.rs` +11, `vm.rs` +5, `sched/tcb.rs` +3,
`ipc/message.rs` +3.

## a-class-rev-corr recount row (2026-09-25 — re-derived post-a-class-rev-corr)

Re-derived under the stated convention at the lane tree:
**246 .rs / 148,238 LoC / 571 lexical unsafe / 135 `asm!`** — +72
LoC net, +0 unsafe, +0 `asm!` over the a-class-corr figure
(148,166 / 571 / 135); the rev-class-1 corrective: `syscall/mod.rs`
+36, `cap/space.rs` +20, `cap/cnode.rs` +7, `sched/tcb.rs` +9.
=======
## R0.1F lifetime and AUD-055 closure (2026-10-23)

AUD-055 is closed in the bounded model and host harness. The outgoing TCB is
`SwitchingOut` with `active_on_cpu` set until the incoming context publishes a
`(index, generation, epoch)` completion; only then does it become `Ready` and
enter a run queue. Claiming `Ready → Running`, wake publication, deletion and
VSpace teardown all revalidate the TCB generation. The deterministic
reproduction (early Ready → second claim/delete/late write) is preserved in
`kernel/logs/solo-integration/aud055-repro-pre-fix.cmd.txt`; the fixed policy
passes `aud055_tests` (12 tests, including barrier races and seeded
interleavings) and the host suite is 944/0/19.

| ID | Property | Evidence | Limit |
|---|---|---|---|
| SCHED-003 | No TCB is runnable or deletable between `switch_to` entry and saved-context completion | `aud055_switch_out_blocks_claim_and_delete_until_context_save`, `aud055_stale_completion_cannot_touch_a_reused_slot` | live assembly completion depends on QEMU |
| SCHED-004 | Wake/timeout/cancel have one observable result | `aud055_wake_during_switch_out_is_deferred_exactly_once`, `aud055_timeout_and_delivery_have_one_observable_result`, barrier wake race | timer and fastpath runtime interleavings in QEMU |
| SCHED-005 | Slot reuse rejects stale queue/timer/reply/mailbox references | `aud055_queued_peer_and_notification_identities_survive_slot_reuse`, generation fields in `TimerEvent`/`MigrationMessage` | all async producers covered by audit, not formal proof |
| MM-003 | VSpace reclaim requires registry claim, no active/pending CR3 and no live TCB users | `destroy_vspace_inner`, `destroy_vspace_for_owner` | hardware/KVM SMP matrix not run |
| MM-004 | Teardown never frees the same frame twice | `PMM::is_free_frame` guard; reaper `after_vspace_destroy` delete; A3 PMM conservation | untyped/A1 overlap is conservatively skipped, not proven free of leaks |

Remaining hardware-dependent work: the `-smp 4` matrix on KVM/hardware, PCID/
INVPCID, CPU hotplug and a general untyped/frame ownership proof.
>>>>>>> origin/solo-integration
