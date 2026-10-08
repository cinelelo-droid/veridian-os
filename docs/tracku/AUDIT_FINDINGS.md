# AUDIT FINDINGS LEDGER — wave1/integration

Consolidated defect queue from the external static-audit agents (gpt6.1 sol), verified by the integrator against source. Status legend: `OPEN` (queued) / `IN-LANE` (fix lane dispatched) / `MERGED` (fix landed + pin green) / `BENIGN` (verified mechanism, benign-by-construction — kept as hardening note) / `CONDITIONAL` (real mechanism whose defect status is contract-dependent — needs an architect ruling before fixing).

## DMA / IOMMU (audit 2026-10-08, 6 findings — all verified)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-DMA-1 | P1 | map_iova non-transactional: SLPT installed, flush fails, no record; caller frees retention | kernel/src/iommu/mod.rs:481-494 | w25-dma-atomicity | IN-LANE |
| F-DMA-2 | P1 | unmap_iova clears SLPT before exact-match record check; Ok(None) on mismatch | kernel/src/iommu/mod.rs:599-620 | w25-dma-record | IN-LANE |
| F-DMA-3 | P1 | SYS_VIRTIO_DMA_UNMAP second flush failure wedges before release+window-clear | kernel/src/syscall/mod.rs:7181-7215 | w25-dma-atomicity | IN-LANE |
| F-DMA-4 | P1 | dma_domain_unmap discards unmap_domain_iova/unmap_domain_fl errors (let _ =) | kernel/src/cap/space.rs:5696-5711 | w25-dma-atomicity | IN-LANE |
| F-DMA-5 | P2 | SLPT intermediate tables leak on partial map failure (no journal rollback) | kernel/src/iommu/intel_vtd.rs:686-708,773-861 | w25-dma-record | IN-LANE |
| F-DMA-6 | P2 | record_window get_or_insert silently drops distinct second window, returns Ok | kernel/src/virtio/handoff.rs:352-364 | w25-dma-record | IN-LANE |

## VSpace / memory (audit 2026-10-08, 5 findings — all verified)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-VMM-1 | P1 | map_page_no_flush overwrites present PTE; shootdown-fail rollback clears instead of restoring | kernel/src/mm/vmm.rs:590-725 | w25-vmm-atomicity | IN-LANE |
| F-VMM-2 | P2 | intermediate page-table frames orphaned on mid-walk OOM | kernel/src/mm/vmm.rs:625-683 | w25-vmm-atomicity | IN-LANE |
| F-VMM-3 | P2 | usercopy validate->copy TOCTOU: partial transfer on concurrent unmap (documented in-source) | kernel/src/mm/usercopy.rs:59-187,289-347 | unassigned | OPEN (design work — usercopy transaction contract) |
| F-VMM-4 | P1 | MMIO rollback clears new leaves but never restores prior leaf/attrs nor remote-invalidates | kernel/src/mm/vmm.rs:198-328 | w25-vmm-atomicity | IN-LANE |
| F-VMM-5 | P2 | destroy_vspace tombstones before walk; mid-walk Err leaves unresumable partial reclaim (documented F-MEM-REV-1-5) | kernel/src/mm/vmm.rs:1987-2137 | unassigned | OPEN (design work — resumable destroy cursor) |

## Capabilities / CNode (audit 2026-10-08, 3 findings — all verified)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-CAP-1 | P1 | destroy_cspace_with traversal crosses registered-root boundary (no root-boundary check) | kernel/src/cap/space.rs:14814-14839 | w25-cap-destroy | QUEUED (brief staged) |
| F-CAP-2 | P1 | destroy traversal follows cap.object_ref without object_gen/CDT-edge validation | kernel/src/cap/space.rs:14824-14838 | w25-cap-destroy | QUEUED (brief staged) |
| F-CAP-3 | P2 | cspace_reaches_cnode containment follows stale edges (documented conservative choice) | kernel/src/cap/space.rs:3399-3459 | w25-cap-destroy | QUEUED (brief staged) |

## IPC / threads (audit 2026-10-08, 1 finding — verified)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-IPC-1 | P1 | notification delivery carries thread_idx only; generation dropped before write+wake | kernel/src/ipc/notification.rs:245-306,423-445; kernel/src/cap/space.rs:14049-14117; kernel/src/syscall/mod.rs:3684-3738 | w25-ipc-signal-gen | QUEUED (brief staged) |

## Scheduler / SMP / timer (audit 2026-10-08, 3 findings — verified)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-SCHED-1 | P1 | idle loop lost wakeup: has_ready check -> restore_interrupts -> hlt with no atomic recheck | kernel/src/sched/scheduler.rs:4916-4964 | w25-sched-idle | QUEUED (brief staged) |
| F-SCHED-2 | P2 | lock-fail timer rearm skips last_programmed_delay update; next tick charges stale elapsed | kernel/src/sched/scheduler.rs:2282-2322 | w25-sched-idle | QUEUED (brief staged) |
| F-SCHED-3 | P2 | migration deadline measured in aggregate cross-CPU timer ticks (MIGRATION_EPOCH), not monotonic time | kernel/src/sched/scheduler.rs:471,1187-1193,2255-2270,1297-1350 | unassigned | CONDITIONAL (contract ruling needed: is the deadline meant as real-time or tick budget?) |

## Arch / exceptions (audit 2026-10-08, 3 findings — verified)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-ARCH-A1 | P1c | usercopy_redirect_target matches ANY CPU's armed window, no execution-context binding | kernel/src/arch/x86_64/interrupts.rs:305-330,388-402,471-488 | unassigned | BENIGN (recover_rip is constant 0x1000 on all CPUs; RIP gate confines matches to copy contexts — keep as hardening note) |
| F-ARCH-A2 | P2 | #GP diagnostic stack dump dereferences rsp-derived addrs with only higher-half numeric check -> secondary exception | kernel/src/arch/x86_64/interrupts.rs:423-431 | w25-arch-diag | QUEUED (brief staged) |
| F-ARCH-A3 | P2 | NMI/#DF handlers use normal serial_println (lock-held) -> diagnostic deadlock | kernel/src/arch/x86_64/interrupts.rs:78-84,229-249,572-577 | w25-arch-diag | QUEUED (brief staged) |

## Boot / loader / spawn (audit 2026-10-08, 6 findings — verified)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-BOOT-1 | P1 | bootloader copies kernel over pages whose AllocateType::Address reservation failed | bootloader/src/main.rs:117-141 | w25-loader-harden | QUEUED (brief staged) |
| F-ELF-1 | P1 | PT_LOAD unaligned p_vaddr: `page_vaddr - p_vaddr` underflows -> wrong bytes copied silently (or panic) | init/src/loader.rs:4287-4307 | w25-loader-harden | QUEUED (brief staged) |
| F-SPAWN-1 | P1 | PayloadStage::Failed still reaches tcb_start ("domain runs payload-less") | init/src/loader.rs:4812-4879 | w25-loader-harden | QUEUED — RULED: spec-declared payload slots are required; payload-fail -> unwind + refuse start |
| F-SPAWN-2 | P1 | spawn_unwind does not undo payload transfer / PAYLOAD_INFO_FRAME / PAYLOAD_HDR_FRAME slots | init/src/loader.rs:3737-3906 | w25-loader-harden | QUEUED (brief staged) |
| F-TAR-1 | P2 | TAR parser unchecked arithmetic (offset+512, data_start+size, result<<3) -> panic/wrap on malformed | init/src/tar.rs:14-113 | w25-loader-harden | QUEUED (brief staged) |
| F-VIRTIO-1 | P2 | spawn_virtio_driver early returns without unwind (VSpace/TCB/CNode/frames leak) | init/src/loader.rs:183-451 | unassigned | OPEN |

## Prior kernel-defect queue (closed)

F-CFG-8 (capability-scan bound) — MERGED @2dcf8d5df · F-INJ-2/3/4 (event injection) — MERGED @7db54d663 · F-ENUM-6 (x2APIC VERSION read-only) — MERGED @4e5512139 · F-TMR-6 — closed previously.

## Resolution protocol

- Integrator updates Status on each merge: IN-LANE at dispatch, MERGED with the merge SHA at landing.
- CONDITIONAL findings get an architect ruling recorded here before a fix lane is dispatched.
- BENIGN findings stay listed (evidence recorded) but consume no lane capacity.
- New audit reports append new sections; IDs never recycle.
