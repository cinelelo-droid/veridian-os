# Kernel invariants
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Transformar pressupostos do kernel em contratos testáveis com IDs estáveis.

## Estado e âmbito

**Scaffold.** Referências atuais: `cap/space.rs:758-885`, `ipc/endpoint.rs:248-302`, `sched/scheduler.rs:1038-1172` e `mm/tlb.rs:75-112`. A presença de código não prova todos os invariantes.

| ID | Invariante | Código relacionado | Teste atual | Lacuna |
| --- | --- | --- | --- | --- |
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

## Decisões pendentes, limitações e atualização

Formalizar handles generation-safe, lock ordering, cleanup idempotente e shootdowns com ack. Atualizar cada ID quando código, teste ou garantia mudar.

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
