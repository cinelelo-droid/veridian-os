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
| SCHED-001 | Thread executa numa CPU | `scheduler.rs:973-1172` | nenhum | stress SMP |
| SCHED-002 | Thread não ocupa duas run queues | `scheduler.rs:1382-1447` | nenhum | migração concorrente |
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

## L13-2 registry owner-death reclamation (sec-remediation r2)

Every global registry/table keyed by an owner (CSpace root, thread index, or
VSpace root) was audited for the question: owner dies without explicit
cleanup — reclaimed, leaked, or stale-usable? After this wave the answer is:

| Registry / table | Keyed by | Owner-death disposition |
| --- | --- | --- |
| `CAP_SPACE` object arrays (cnodes, untypeds, endpoints, notifications, tcbs, frames, vms, vcpus, gmems, dma_domains) | object id via CDT | `destroy_cspace` frees the tree; the bounded internal orphan sweep (`orphan_cursor` + `ORPHAN_STATE` epoch) retries retained objects — RECLAIMED |
| `CDT` derivation edges | cap slot | dies with the owning CSpace — RECLAIMED |
| `PENDING_RECLAIM` / `CLAIMED_RECLAIM` | DmaDomain slot id (generation-exact `ObjectHandle`) | bounded quiesce queue; `purge_pending_reclaim` on free + `drain_pending_reclaim` retries — RECLAIMED (bounded at `MAX_DMA_DOMAINS`) |
| `CREATED_VSPACES` | VSpace root + `owner_cspace_root` | owner teardown via `SYS_VSPACE_DESTROY` (L-09 SpawnGuard step 7 — owner-exact claim, runs after the cap revokes so `unmap_frame_translations` still pins the live record) + `sweep_dead_owner_vspaces` at the reclaim drain points (L13 r1) — RECLAIMED |
| `PENDING_EXIT_VSPACES` | VSpace root | `reap_exited_thread` retries at every switch; pin/"in-flight"/live-CPU refusals are transient — RECLAIMED |
| `BOUND_INTERRUPTS` | IRQ + notification cap (generation-exact) | **this wave**: `sweep_dead_irq_bindings` at the same drain points + `unbind_irq_if_dead` fast-prune inside `trigger_hardware_interrupt`; `ioapic::mask` precedes slot drop — RECLAIMED |
| `THREADS` / `KERNEL_STACKS` | thread index | `delete_thread`/`reap_exited_thread` free the slot + stack — RECLAIMED |
| `CORE_QUEUES` (+ `timer_queue`) / endpoint wait queues | CPU / inside endpoint objects | apex `is_live_waiter` gate + `remove_thread(_timed_out)_from_ipc_queues`; dead timer events purged at tick — PURGED |
| `PUSH_MAILBOXES` / `PULL_REQUESTS` | CPU | transient migration messages, bounded Q8 — no owner-keyed state |
| DmaDomain `notification` + broker `attachment_issued` | per-object `ObjectHandle` / domain token | dies with the domain object; broker claims released by `clear_dma_attachments_for_domain` (R-16-F) — RECLAIMED |
| `VIRTIO_DEVICES` | device id | device-scoped kernel-lifetime table — deliberately NOT owner-keyed (DELIBERATE GAP) |
| `VM_AUTHORITIES` | provisioning slot | kernel-internal mint-once table — deliberately NOT owner-keyed (DELIBERATE GAP) |

The wave also closes the check-then-walk TOCTOU on every foreign-VSpace
page-table walk: `pin_vspace_walk`/`unpin_vspace_walk` claim the
`VSpaceRecord.walk_pins` counter under one `CREATED_VSPACES` hold, and
`claim_vspace_destroy` refuses (never waits) while a pin is held — every
destroy entry retries on a later pass, which keeps the pin deadlock-free.
Walkers pinned: `unmap_frame_translations`, `copy_to_user_in_vspace`,
`delete_thread`/`release_provisioned_user_stack` provisioned-stack unmaps,
`r01e_trace_tcb` diagnostic walks, `SYS_FRAME_UNMAP`/`SYS_FRAME_PROTECT`
cross-CSpace mapping loops, `SYS_TCB_CONFIGURE` stack provisioning, and
the `SYS_FRAME_MAP` `target_vspace` path. Callers' own VSpaces are
documented pin-free (CPU affinity + live thread reference refuse destroy
for the whole syscall). Refused pins fail closed: retain/degrade, never
touch freed tables; saturation (`MAX_VSPACE_WALK_PINS` = 16) fails closed.

Bounded deliberate gaps: a dead binding whose IRQ never re-fires lingers
until the next drain point (≤16 slots, masked on prune — no storm);
`VIRTIO_DEVICES`/`VM_AUTHORITIES` are kernel-lifetime tables by design;
an unregistered live VSpace stays the C2-N1 unprovable class (retain,
never guess).

Host evidence: `sec13_vspace_hygiene` r2 wave (walk-pin refusal classes,
destroy/sweep deferral, `unmap_frame_translations` retain-under-teardown,
IRQ sweep drop+mask/keep/identity-exact/drain-point integration) — 26
tests; suite green at 1439 passed / 0 failed / 19 ignored.

## L13-3 feature-gated registry owner-death reclamation (sec-remediation r3)

The r1/r2 inventory covered default-build registries. This wave audits the
state that exists only under Cargo features — every registry, table, or
binding a feature arm introduces — against the same question: owner dies
without explicit cleanup — reclaimed, leaked, or stale-usable?

| Feature | Registry / table | Keyed by | Owner-death disposition |
| --- | --- | --- | --- |
| `iommu-program` | `SMOKE_MANAGER` (`IommuManager.units`/`domains`/`assignments`/`table_pages`) | internal `DmaDomainId` | device/boot-lifetime; creators are `program()`, `selftest::run_selftest`, and `virtio::boot_selftest` provisioning only — NOT owner-keyed. `run_selftest` consumes one `domains` slot + one `table_pages` slot + its PMM root page per boot by design (no free API exists; bounded at `MAX_DMA_DOMAINS`=8 / `MAX_TABLE_PAGES`=32) |
| `iommu-program` | `VirtioDeviceEntry.iommu_domain` + `window` + `queues` | device handle (no owner field) | STALE-USABLE — see sharpened gap below |
| `iommu` (object model is unconditional; fault path is feature-exercised) | `DmaDomainObject.notification` binding | generation-exact `ObjectHandle` | signaled only while the exact instance lives; a dead target is released on the next fault and the field dies with the domain object — RECLAIMED (the interim stale value is inert: generation mismatch can never signal) |
| `iommu` | `DmaDomainObject.attached_devices` / broker `attachment_issued` | domain token (id+generation) | `clear_dma_attachments_for_domain` in `free_dma_domain` (R-16-F), on both destroy and orphan-sweep paths — RECLAIMED. Production `dma_domain_attach_device` is `UnsupportedBackend`; nothing populates claims today |
| `iommu` | `PENDING_RECLAIM`/`CLAIMED_RECLAIM` (quarantine queue) + `Quarantined`/`fault_log` | domain slot id | bounded quiesce queue drained at the reclaim drain points (r2); per-object lifecycle/log dies with the object — RECLAIMED |
| `iommu` | `DmaDomainObject.iommu_domain` field | per-object | declared for a future attach path; never written (always `None`) — dead field, no leak channel |
| `gcp-exec` | `Negotiation`/`Handshake`/`GuestControlPlane`/`SupervisorControlPlane`/`GrantRegistry`/`ServiceRegistry`/`ComponentRegistry`/`OutboundRequestTracker`/`InboundRequestLedger`/`StreamDecoder` | caller-owned structs | zero kernel-side statics and zero kernel-side instantiation — transport + sessions live in userland by design; NO owner-keyed kernel state exists to reclaim |
| `r01b-runtime-ipc` | `r01b3_trace::SEQUENCE`; `ipc_test::ARMED_POINT` | none (global atomics) | stateless trace counter + a single global one-shot fault latch (`AtomicU8`, consumed on take). A dead armer leaves at most one armed fault point that the next matching transaction consumes — BY DESIGN (fixture semantics), bounded at 1 byte |
| `pi-inheritance` + `pi-inheritance-order` | TCB `effective_priority`/`donated_by`/`pi_donated_to`/`ready_pri`; `IpcEndpoint.pi_counterpart` | thread index | donor death: `delete_thread` takes `pi_donated_to` and runs `pi_release_at` on the peer after dropping scheduler locks — RECLAIMED. Recipient death: the `donated_by` record dies with the slot; the donor's stale `pi_donated_to` edge to the dead index is TRANSIENT-STALE — offer/release refuse `None`/dying slots, and on a recycled slot a misdirected donation can inflate an innocent thread's effective priority for the bounded window until the donor's wait ends or it moves its edge (single-record, `apply_release` cannot strip a legitimately named record, depth-bounded `MAX_DONATION_DEPTH`=4). Feature compile is BROKEN standalone — see matrix; L10 owns the wiring |
| `linux-guest-96m` | `LINUX_GUEST_RAM_MIB` (=96 vs 128) | compile-time constant | selects a constant; zero state |
| `virtio`/`pci-program`/`storage-d1` | `VIRTIO_DEVICES` (`active`/`handed_off`/`window`/`queues`/`fault_observed`/`owner_cspace_root`) | device handle → owning CSpace root (`owner_cspace_root`, stamped at `bind_virtio_to_cnode_slot`); `VirtioDevice` caps remain non-registry bearer tokens (`registry_table() → None`, `object_gen = GEN_NONE`) | RECLAIMED (L13-4) — `sweep_dead_virtio_devices` at the reclaim drain points runs lawful per-state teardown; see the closed-gap record below |
| `virtio`/`pci-program`/`storage-d1` | `TRANSLATION_LOGGED`/`D1_FAULT_LOGGED`/`ROUNDTRIP_LATCHED`; `NEXT_NEGOTIATION_ID`/`NEXT_MEMORY_DOMAIN_ID`/`NEXT_DEVICE_ID` | global atomics | once-only latches + monotonic identity allocators — not owner-keyed, non-leak |
| `virtio`/`pci-program` | `PHASE2_STATE`/`PHASE2_BROKER` | kernel singletons | boot-installed before user-space; kernel-lifetime by design — not owner-keyed |

**Sharpened gap — `VIRTIO_DEVICES` under `iommu-program`.** The r2 wave
adjudicated this table as a deliberately device-scoped, kernel-lifetime
DELIBERATE GAP. The feature arms sharpen the consequence: with
`iommu-program`, `SYS_VIRTIO_DMA_MAP` programs real second-level hardware
translations (`iova ==` owner VA, `hpa ==` a frame backing the caller's
VSpace) into the entry's bound `IommuManager` domain, and records it in
`entry.window`. No `dma_ref_count` or cap-system pin protects the backing
frames — the mapping is a raw VA→HPA translation. When the owning CSpace
dies without `revoke_device`, the frames are freed and reused while the
device's hardware context still routes DMA at them: a live-device
stale-translation window, not merely a slot leak. The entry also records
no owner identity, so no sweep can attribute it, and `handed_off`'s
mint-once latch permanently blocks re-issue (bounded: ≤4 devices).
Disposition unchanged: retain, never guess — but the fix is now
*security-motivated*, not just hygiene: record `owner_cspace_root` at
`bind_virtio_to_cnode_slot` time (same shape as `CREATED_VSPACES`), then
run the lawful `revoke_device` teardown (unmap+flush precede
observability) from a drain point. That moves hardware side effects into
the reclaim path and therefore needs architect sign-off — documented, not
implemented here.

**L13-4 CLOSURE (implemented, lane/13-sec-remediation r4).** The
remediation landed exactly in the shape this audit prescribed:

* `VirtioDeviceEntry.owner_cspace_root: u64` — `0` = kernel-owned /
  never-bound (the same unattributed class `CREATED_VSPACES` uses; the
  sweep never touches it). Stamped atomically with the mint-once latch:
  `mark_handed_off(handle, root_cnode_id)` runs inside the binder's
  `CAP_SPACE` hold (`CAP_SPACE` → `VIRTIO_DEVICES`, the only legal
  direction), so the tag can never describe a losing mint race. Entry
  creation sites: `VirtioDeviceEntry::new` is the sole constructor and
  `register_device` the sole insertion funnel (`owner = 0`);
  `mark_handed_off` via `bind_virtio_to_cnode_slot` is the only
  attribution write.
* `sweep_dead_virtio_devices()` runs at the three reclaim drain points
  (`drain_pending_reclaim`, `destroy_cspace`, `destroy_cspace_handle`
  tails, beside `sweep_dead_irq_bindings`), gated
  `#[cfg(any(feature = "virtio", test))]`. Snapshot under the table lock
  alone → `cspace_root_live` probe with nothing held → per-state lawful
  teardown (the F-11/apex state machine at handoff scope):
  `active`+driven (recorded window, armed queue, or fault) →
  `revoke_device` (Bound/Active→Revoked: unmap+flush, armed-queue fault
  probe, MMIO reset) then tombstone — `active=false`,
  `handed_off`/`owner` cleared, `iommu_domain`/`window`/`queues`/
  `fault_observed` dropped; `active`+never-driven → the
  `release_provisioned` analogue (Provisioned→Unprovisioned): latch and
  attribution cleared, `active` and the provision-time `iommu_domain`
  retained (device-lifetime, provably mapping-free without a recorded
  window) so a LIVE owner can re-bind; `!active` → bookkeeping clear
  only (no second ceremony on a quiesced device). Teardown is
  identity-gated on the snapshotted owner, so a re-attributed slot is
  never touched. A tombstoned slot is NOT freed: a recycled index would
  let stale generation-less bearer caps alias a re-registered device.
* Mint-once policy: the latch is owner-scoped and **cleared on sweep**.
  Between owner death and the next drain point a bind still refuses
  `AlreadyHandedOff` — bounded by the drain cadence and fail-closed,
  since minting pre-teardown could hand a live caller a device whose
  stale translations still point at the dead owner's frames.
  Post-sweep: a released (never-driven) device re-binds immediately; a
  revoked device refuses on `DeviceInactive` — the truthful verdict,
  never the dead latch.
* ~~Caveat parity: `owner_cspace_root` is a bare id~~ — SUPERSEDED by
  L13-6 (below): the tag is now the generation-exact
  `(id, generation)` handle; a recycled root id cannot defer the
  sweep.

Host coverage: `sec13_virtio_owner` (11 tests — driven→tombstone,
undriven→release+re-issue to a live second owner, per-owner isolation,
both drain-point wirings, recycled-id deferral, pre-sweep latch
refusal, source pins).

**No mechanical leak found.** Every other feature-gated state above is
either reclaimed by the existing machinery, stateless, monotonic, or
bounded by design; nothing in this surface admits a safe sweep+claim fix
short of the adjudicated design change just described.

**Feature compile matrix** (`cargo check -p veridian-kernel --target
x86_64-unknown-none --features <f>`, this worktree, 2026-10-15):

| Feature | Result |
| --- | --- |
| `iommu-program` | PASS (warnings only) |
| `gcp-exec` | PASS |
| `r01b-runtime-ipc` | PASS |
| `linux-guest-96m` | PASS |
| `virtio` | PASS |
| `pci-program` | PASS |
| `storage-d1` | PASS |
| `pi-inheritance` | **FAIL** — E0433 `pi_selftest` unresolved at `sched/mod.rs:43`: the call site is gated on `pi-inheritance` alone while `mod pi_selftest` requires `all(pi-inheritance, bringup-self-tests)`. *(Resolved by merged lane-10 `6fa4817` — now PASS; see L13-6 re-run below.)* |
| `pi-inheritance-order` | **FAIL** — same E0433 (implies `pi-inheritance`). *(Resolved — now PASS; see L13-6 re-run below.)* |
| `pi-inheritance,bringup-self-tests` | PASS |

The `pi-inheritance` standalone break was lane 10's in-flight wiring —
fixed by lane-10 `6fa4817` (merged via `integration/native-alpha`);
both rows compile clean as of the L13-6 matrix re-run.

## L13-5 non-registry bearer-token audit + TCB bound-thread generation stamp (sec-remediation r5)

L13-4 closed the `VirtioDevice` hole (non-registry bearer tokens naming
`VIRTIO_DEVICES` state with no generation and no reclaim channel). This
wave enumerates the whole class — every `CapType` whose
`registry_table()` returns `None` / carries `GEN_NONE` — plus the
registry-object *interior references* that bypass generation machinery.

| `CapType` (non-registry) | Names | Owner-death / stale-alias disposition |
| --- | --- | --- |
| `Null` | nothing | sentinel, no authority — SAFE |
| `VSpace` | phys page-table root → `VSpaceRecord` | `sweep_dead_owner_vspaces` at the reclaim drains; `owner_cspace_root` is the generation-exact handle since L13-6 (the bare-id deferral is closed) — RECLAIMED (L13 r1) |
| `IoPort` | `[start,end]` range encoded in `object_ref` | effects are copied into the target `Tcb::allowed_io_ranges`; recomputed on revoke — names no mutable registry object — SAFE |
| `Interrupt` | IRQ range encoded in `object_ref` | source/range authority only; the live binding is a generation-exact `Notification` capability + `sweep_dead_irq_bindings` (IOAPIC mask before slot drop) — RECLAIMED (L13-2) |
| `Policy` | authority token, `object_ref = 0` | names no mutable object; same-root/cross-root target gates landed with lane-14 — SAFE |
| `SharedFrame` | inert token (IPC-transfer-excluded; no syscall verb consumes it) | names no kernel state — SAFE |
| `VirtioDevice` | `VIRTIO_DEVICES` entry | L13-4 closure: `owner_cspace_root` stamp + `sweep_dead_virtio_devices` + tombstone-no-recycle — CLOSED |

Registry-backed types audited for interior bare references:

| Interior reference | Disposition |
| --- | --- |
| Endpoint/notification wait-queue entries | `(idx, generation)` peers — gen-gated since lane-03; `remove_thread(_timed_out)_from_ipc_queues` — SAFE |
| `BoundInterrupt.notification` | full generation-exact `Capability`; `cap_still_live` probe — SAFE |
| `DmaDomainObject.notification` | generation-exact `ObjectHandle`; domain teardown drops it — SAFE |
| `VmObject.vcpu_table` / `VcpuObject.vm_id` / `gmem_id` | bare ids, but every free path is `live_handle`/`slot_matches_handle`-authoritative with identity-checked table clears; children never outlive the parent pass — SAFE |
| `Tcb.{fault_handler, cspace_root}` | full `Capability` values; `cspace_root` additionally pins the CNode via `PinReason::CspaceRoot` — SAFE |
| `Tcb.{reply_thread, pi_donated_to, donated_by, pi_counterpart}` | transient intra-scheduler indices, die with the TCB (PI fields are the lane-10 documented TRANSIENT-STALE scope) — SAFE |
| `TcbObject.bound_thread_idx` | **CONFIRMED HOLE → CLOSED this wave** |

**The hole.** A `Tcb` capability is registry-backed and generation-exact,
but the *object* bound its scheduler target as a bare `THREADS` slot
index. `scheduler::delete_thread` frees the slot and a later
`Tcb::new` recycles it; a TCB object retained in a sibling CSpace (the
A3 contract deliberately refuses CSpace destruction while it owns a TCB
object) then kept naming — and controlling — the recycled occupant for
every `bound_tcb_thread_idx` consumer (`TCB_DELETE`, `SET_PRIORITY`,
`SUSPEND`, `RESUME`, `CONFIGURE`, `START`, fault-handler/snapshot/reply,
`IOPORT_ENABLE`, `SET_AFFINITY`) and for
`caller_has_tcb_write_cap_for_vspace`.

**The fix (same pattern as the IPC-queue `(idx, generation)` peers).**

* `TcbObject.bound_thread_gen: u64` is stamped from `Tcb::generation`
  inside `bind_thread` (CAP_SPACE → THREADS, the lawful direction).
  Production generations are monotonic ≥ 1 (`NEXT_GENERATION` starts at
  1); a binding stamped while the slot is empty records 0 and can never
  alias a real thread.
* `bound_tcb_thread_idx` resolves the stamped pair generation-exact —
  `with_tcb_mut(idx, |t| t.generation == bound_gen)` — and refuses
  "bound thread no longer exists" on miss. The stale pair stays stored
  but inert: no consumer can fire it.
* `caller_has_tcb_write_cap_for_vspace` applies the same gen check, so a
  dead binding confers no authority over a recycled thread's VSpace.
* Re-issue policy: `bound_thread_live_idx` (the bind-gate probe in
  `SYS_TCB_CREATE` × 2, `SYS_TCB_BIND_CURRENT`, `SYS_TCB_BIND_THREAD`)
  tombstones a dead binding and treats the object as unbound — a
  WRITE-only cap may re-bind it. Rebind over a *live* foreign binding
  still requires REVOKE (unchanged).
* No sweep/latch needed: unlike VIRTIO_DEVICES there is no long-running
  teardown at death; the binding self-invalidates at resolution, so
  `delete_thread` never touches CAP_SPACE (THREADS → CAP_SPACE remains
  forbidden).

Host coverage: `sec_capiso` L13-5 wave — `bound_tcb_stale_binding_refuses_recycled_slot`,
`bound_tcb_dead_binding_reissue_without_revoke`,
`bound_tcb_tombstone_cannot_alias_new_instance` (3 tests).

## L13-6 generation-exact CSpace-owner attribution (sec-remediation r6)

Every `owner_cspace_root` consumer enumerated in the earlier waves stored
the *bare* CNode registry id. CNode slots recycle (`alloc_object` bumps
`RegistrySlot.generation` on reuse and retires the slot after overflow),
so a recycled root id read live to `cspace_root_live` and deferred an
orphan's reclaim to the newer occupant's teardown — bounded drift,
closed here rather than merely documented.

* `OWNER_ROOT_NONE = ObjectHandle { id: 0, generation: GEN_NONE }`
  (`cap/capability.rs`) is the unattributed kernel/bootstrap class —
  registry ids are 1-based, so `id == 0` never names a live slot: exempt
  from per-owner quotas, never a sweep candidate, dead to
  `slot_matches_handle`.
* `CapabilitySpace::cspace_root_stamp(root_id)` resolves a bare root id
  into the generation-exact `ObjectHandle` *inside the caller's
  CAP_SPACE hold*; a dead/absent id degrades to `(id, GEN_NONE)`, which
  no live instance can ever equal (allocation always assigns
  generation ≥ 1) — it reads dead to `cspace_root_live` and fails every
  owner-equality gate rather than minting an unattributed record.
* `cspace_root_live(owner: ObjectHandle)` is the generation-exact probe
  (`slot_matches_handle(CapType::CNode, owner)`) — the verdict is
  terminal at the stamped owner's death: no deferral to a slot
  re-occupant and never a claim on the wrong generation.

Attribution sites converted to the stamped handle:

| Site | Stamp source | Consumer |
| --- | --- | --- |
| `VSpaceRecord.owner_cspace_root` | `current_cspace_root().object_handle()` (SYS_VSPACE_CREATE) / `cap.object_handle()` (loader + component spawn) | orphan sweep `cspace_root_live` + `destroy_vspace_orphan` owner-match claim + per-owner quota + `caller_can_use_vspace` |
| `VirtioDeviceEntry.owner_cspace_root` | `cspace_root_stamp(root_cnode_id)` in `bind_virtio_to_cnode_slot` | `sweep_dead_virtio_devices` liveness + `sweep_dead_owner_entry`/`tombstone_dead_entry`/`release_dead_entry` identity gates |
| `FrameObject.owner_cspace_root` | `cspace_root_stamp(root_cnode_id)` at Frame/IoMem retype | IPC deposit cross-CSpace REVOKE gate (full-handle compare vs receiver root) + SYS_FRAME_* owner/share gates |
| `FrameMapping.mapper_cspace_root` | `add_mapping(..., caller_root)` stamped from the syscall's `object_handle()` | SYS_FRAME_UNMAP / SYS_FRAME_PROTECT mapper-equality gates |
| `caller_has_tcb_write_cap_for_vspace` | caller `object_handle()` | `slot_matches_handle` gate before the CNode walk — a stale cap naming a recycled slot refuses outright |

IRQ bindings needed no conversion: `BoundInterrupt.notification` is a
full `Capability` and `sweep_dead_irq_bindings` already probes
`cap_still_live` (slot generation + CDT edge) — exact since L13-2.

Host coverage: `sec13_virtio_owner` adds
`recycled_owner_id_sweeps_dead_gen_and_spares_reowner` (dead generation
swept immediately while the same-id re-occupant stays live and
untouched) and
`recycled_owner_live_reowner_devices_survive_dead_gen_sweep` (the
re-owner's own bound device is never tombstoned by the dead stamp;
its teardown completes on the re-owner's true death).
`sec13_vspace_hygiene` / `sec15_syscall_ipc` / `sec_capiso` /
`r19_*` / `mm_*` fixtures carry the handle through register/claim/
mapper sites (`live_root_handle` mirrors `cspace_root_stamp`).
Suite green: 1553 passed / 0 failed / 19 ignored.

Feature compile matrix re-run (same command shape as §L13-3,
`cargo check -p veridian-kernel --target x86_64-unknown-none --features
<f>`, post-merge worktree):

| Feature | Result |
| --- | --- |
| `iommu-program` | PASS |
| `gcp-exec` | PASS |
| `r01b-runtime-ipc` | PASS |
| `linux-guest-96m` | PASS |
| `virtio` | PASS |
| `pci-program` | PASS |
| `storage-d1` | PASS |
| `pi-inheritance` | PASS (lane-10 `6fa4817` call-site cfg fix merged) |
| `pi-inheritance-order` | PASS (same) |
| `pi-inheritance,bringup-self-tests` | PASS |

The `pi-inheritance` standalone break is lane 10's in-flight wiring —
documented, not fixed by this lane.


## L-09 per-principal CDT breadth quota (memory-mm)

Closes the deferred lane-14 finding F-L14-2 (same cross-tenant DoS class as
the original P0-2 audit item). `MAX_CDT_DEPTH = 64` bounds delegation-chain
depth, but sibling breadth was previously bounded only by the global
`MAX_CDT_NODES = 12288` pool: a hostile principal minting/retyping caps in a
loop could pin the entire edge pool and starve every other tenant.

Bound, enforced inside `CDT::derive`/`CDT::create_root` so every path --
retype, mint, copy, Vm-family spawn, DmaDomain create, IPC deposit -- is
charged with no bypass:

| Share | Ceiling | Rationale |
| --- | --- | --- |
| Standard principal (`CDT_QUOTA_PER_PRINCIPAL`) | `MAX_CDT_NODES / 4` = 3072 live edges | one hostile tenant can pin at most 1/4 of the pool; global exhaustion needs >= 4 colluding tenants instead of one loop |
| SystemManager bootstrap root (`CDT_QUOTA_BOOTSTRAP`) | `3 * MAX_CDT_NODES / 4` = 9216 | the ADR-0005 grant model banks every agent-provisioned frame edge inside init-owned tank CNodes (~4.6k default profile, ~8k worst-case mem+image grants); a standard share would kill agent spawn |

Charging is HOLDER-PAYS: each live node carries the generation-exact
identity `(cnode_generation << 32) | cnode_id` of the CSpace root the cap
was installed into. The holder is exactly the principal that can revoke the
cap and reclaim the charge -- initiator-pays would let a receiver pin a
sender's quota by not revoking deposited caps. IPC deposits therefore
charge the receiver.

Refund is per-node in `free_node`: single revokes and every node of a
cascade each release exactly their own owner, so mixed-owner subtrees
account correctly. Quota keys are generation-exact: a recycled root-CNode
slot starts a fresh counter (never inherits the dead owner's charge), and
freeing a dead owner's orphan nodes refunds neither the dead counter nor
the live owner's. A quota refusal is typed (`CdtError::QuotaExhausted`,
"CDT node quota exhausted for CSpace owner") and burns no pool slot.

Accounting safety: charge runs only after `alloc_node` succeeds; the
counter reset lives in `CDT::init` (host fixtures re-init the static tree);
`quota_release` is generation-checked and saturating so it can never
panic or double-refund a recycle path.

Host evidence: `sec_cdt_quota` (8 tests -- exhaustion isolation, typed
refusal, revoke/cascade refunds, IPC receiver-pays + fail-closed rollback,
generation-exact reset and orphan-leak) plus `cap::cdt` unit tests (3).

## L-14 idle-reserved TCB indices are unreachable by every thread verb (sec-capiso)

Closes the Lane-10 adjudication §10 residual. Lane-10 gated the *migration*
funnel (`migration_candidate_is_legal` on `set_affinity`,
`migrate_thread_core`, `begin_remote_migration`, `request_current_thread_migration`,
mailbox delivery, work stealing, `do_switch_inner`) but left the
non-migration verbs on the claim that their required states make idle TCBs
(indices `0..CORE_QUEUE_COUNT = 0..4`) unreachable.

Adversarial review disproved that claim: `init_ap_idle` installs idle TCBs
as `ThreadState::Running`, and `reschedule_current_inner` transitions a
preempted idle to `Ready` inside its core's ready list — so any verb whose
state gate admits `Ready`/`Running`/`!= Running` admits an idle, and the
Suspended-path verbs admit one transitively. Per-verb verdict:

| Verb | Idle-state reachability | Verdict | Gate landed |
| --- | --- | --- | --- |
| `suspend_thread` | REACHABLE — preempted idle is `Ready`; the Ready arm admits it | gated | `is_idle_thread_index` → `"cannot suspend an idle-reserved thread"` |
| `set_thread_priority` | REACHABLE — no state precondition at all; a reprioritised idle is re-pushed at the new priority and starves real work | gated | `"cannot set priority on an idle-reserved thread"` |
| `resume_thread` | REACHABLE (transitive) — only a suspend away once `suspend_thread` is closable; resume re-queues at the stored priority | gated | `"cannot resume an idle-reserved thread"` |
| `delete_thread` | REACHABLE — a `Ready`, non-current idle passes the not-current/vCPU/deferred-switch-out gates; freeing its slot leaves `q.idle_idx` dangling → next pick hands `do_switch_inner` a `None` entry (vspace + kernel stack both zero) | gated | `"cannot delete an idle-reserved thread"` |
| `configure_user_thread` | REACHABLE — `state != Running` does not exclude a `Ready` idle; would rewrite `switch_ctx` to a user frame + caller-chosen PML4 consumed by the next idle-fallback dispatch | gated | `"cannot configure an idle-reserved thread"` |
| `start_thread` | REACHABLE (transitive) — today's refusal rides on `context.rip == 0`, which a configure would clear; not a durable proof | gated | `"cannot start an idle-reserved thread"` |
| `fault_reply_thread` | UNREACHABLE-PROOF — requires `Faulted`/`BlockedOnException`, and `handle_user_fault` only routes `frame.cs & 3 == 3`; idles never run ring 3. Gated anyway (defence-in-depth) so the exclusion does not depend on that routing staying intact | unreachable-proof + gated | `"cannot fault-reply an idle-reserved thread"` |

Every gate is placed between the `thread_idx >= MAX_THREADS` bound and the
first `THREADS[thread_idx]` access, returning a typed fail-closed error in
the same idiom as `migration_candidate_is_legal`.

Two adjacent closures in the same invariant class:

* `unblock_thread_at` — not a capability verb, but an idle index is never a
  legitimate wake target (idles are never IPC-blocked; reaching here implies
  a corrupted queue entry). Silent early-return before `THREADS` access,
  matching the drop semantics of the pop-receipt gate it composes with.
* `thread_idx_by_tid` — the raw-TID oracle behind `SYS_TCB_BIND_THREAD`,
  `SYS_TCB_MIGRATE` and `SYS_POLICY_INJECT`. Idle TCBs carry real positive
  TIDs for log readability, so they were TID-addressable; the scan now skips
  the idle band. The downstream `thread_cspace_root_handle` refusal (idles
  have no CSpace root) was incidental, not a contract — syscall-layer
  rootless checks do not protect internal callers or `bind_thread`'s
  `(idx, generation)` stamp.

Not gated (reviewed, no target-side idle acceptance): `TcbObject::bind_thread`
(stamps whatever idx the TID oracle or BIND_CURRENT hands it — both inputs
now exclude idles, and every consumer verb refuses them anyway),
`dma_domain_bind_notification` (binds a notification cap to a DMA domain —
no thread index), IRQ-bound notification wakeups (waiter idx originates from
a real `SYS_WAIT` block; the primitive-level `unblock_thread_at` guard is
the last line), `enter_vcpu_run`/`ensure_fpu_saved`/`record_pending_exit`/
`reap_exited_thread` (driven by the current/running thread — never an idle
at a syscall boundary).

Host evidence: `sec15_syscall_ipc::gate_scheduler_verbs_refuse_idle_reserved_index`
pins gate-before-first-`THREADS`-access and the typed error for all seven
verbs plus `unblock_thread_at`, and pins the idle-band skip inside
`thread_idx_by_tid`; the `sec_capiso` fixtures moved into the dynamic band
(idx ≥ 4, `MAX_THREADS` 8→12) with negative fixtures proving an idle slot
never resolves by TID. Lane-10's `idle_reserved_indices_can_never_enter_remote_migration`
continues to pin the migration funnel.
