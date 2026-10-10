# AUDIT FINDINGS LEDGER — wave1/integration

Consolidated defect queue from the external static-audit agents (gpt6.1 sol), verified by the integrator against source. Status legend: `OPEN` (queued) / `IN-LANE` (fix lane dispatched) / `MERGED` (fix landed + pin green) / `BENIGN` (verified mechanism, benign-by-construction — kept as hardening note) / `CONDITIONAL` (real mechanism whose defect status is contract-dependent — needs an architect ruling before fixing).

## DMA / IOMMU (audit 2026-10-08, 6 findings — all verified)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-DMA-1 | P1 | map_iova non-transactional: SLPT installed, flush fails, no record; caller frees retention | kernel/src/iommu/mod.rs:481-494 | w25-dma-atomicity | MERGED @715117087 (w25-dma-atomicity) |
| F-DMA-2 | P1 | unmap_iova clears SLPT before exact-match record check; Ok(None) on mismatch | kernel/src/iommu/mod.rs:599-620 | w25-dma-record | MERGED @af8573251 (w25-dma-record) |
| F-DMA-3 | P1 | SYS_VIRTIO_DMA_UNMAP second flush failure wedges before release+window-clear | kernel/src/syscall/mod.rs:7181-7215 | w25-dma-atomicity | MERGED @715117087 (w25-dma-atomicity) |
| F-DMA-4 | P1 | dma_domain_unmap discards unmap_domain_iova/unmap_domain_fl errors (let _ =) | kernel/src/cap/space.rs:5696-5711 | w25-dma-atomicity | MERGED @715117087 (w25-dma-atomicity) |
| F-DMA-5 | P2 | SLPT intermediate tables leak on partial map failure (no journal rollback) | kernel/src/iommu/intel_vtd.rs:686-708,773-861 | w25-dma-record | MERGED @af8573251 (w25-dma-record) |
| F-DMA-6 | P2 | record_window get_or_insert silently drops distinct second window, returns Ok | kernel/src/virtio/handoff.rs:352-364 | w25-dma-record | MERGED @af8573251 (w25-dma-record) |

## VSpace / memory (audit 2026-10-08, 5 findings — all verified)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-VMM-1 | P1 | map_page_no_flush overwrites present PTE; shootdown-fail rollback clears instead of restoring | kernel/src/mm/vmm.rs:590-725 | w25-vmm-atomicity | MERGED @f9071a0f9 (w25-vmm-atomicity) |
| F-VMM-2 | P2 | intermediate page-table frames orphaned on mid-walk OOM | kernel/src/mm/vmm.rs:625-683 | w25-vmm-atomicity | MERGED @f9071a0f9 (w25-vmm-atomicity) |
| F-VMM-3 | P2 | usercopy validate->copy TOCTOU: partial transfer on concurrent unmap (documented in-source) | kernel/src/mm/usercopy.rs:59-187,289-347 | -- | BENIGN (ruling 2026-10-08): contract already documented in-source (F-MM-1-10) and matches the Linux model -- non-atomic validate-then-copy, Err on fault, partial-prefix possible; safety enforced by the per-CPU recovery window; Err semantics honest (caller must not trust dst). Hardening note: optional caller-audit for dst-use-after-Err; bytes-copied return would improve diagnostics but Err is correct |
| F-VMM-4 | P1 | MMIO rollback clears new leaves but never restores prior leaf/attrs nor remote-invalidates | kernel/src/mm/vmm.rs:198-328 | w25-vmm-atomicity | MERGED @f9071a0f9 (w25-vmm-atomicity) |
| F-VMM-5 | P2 | destroy_vspace tombstones before walk; mid-walk Err leaves unresumable partial reclaim (documented F-MEM-REV-1-5) | kernel/src/mm/vmm.rs:1987-2137 | fix queue (vmm-destroy) | MERGED @3a7a8488c |

## Capabilities / CNode (audit 2026-10-08, 3 findings — all verified)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-CAP-1 | P1 | destroy_cspace_with traversal crosses registered-root boundary (no root-boundary check) | kernel/src/cap/space.rs:14814-14839 | w25-cap-destroy | MERGED @14e1b3d66 |
| F-CAP-2 | P1 | destroy traversal follows cap.object_ref without object_gen/CDT-edge validation | kernel/src/cap/space.rs:14824-14838 | w25-cap-destroy | MERGED @14e1b3d66 |
| F-CAP-3 | P2 | cspace_reaches_cnode containment follows stale edges (documented conservative choice) | kernel/src/cap/space.rs:3399-3459 | w25-cap-destroy | MERGED @14e1b3d66 |

## IPC / threads (audit 2026-10-08, 1 finding — verified)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-IPC-1 | P1 | notification delivery carries thread_idx only; generation dropped before write+wake | kernel/src/ipc/notification.rs:245-306,423-445; kernel/src/cap/space.rs:14049-14117; kernel/src/syscall/mod.rs:3684-3738 | w25-ipc-signal-gen | MERGED @af9a99a1d |

## Scheduler / SMP / timer (audit 2026-10-08, 3 findings — verified)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-SCHED-1 | P1 | idle loop lost wakeup: has_ready check -> restore_interrupts -> hlt with no atomic recheck | kernel/src/sched/scheduler.rs:4916-4964 | w25-sched-idle | MERGED @b18eb0a2f |
| F-SCHED-2 | P2 | lock-fail timer rearm skips last_programmed_delay update; next tick charges stale elapsed | kernel/src/sched/scheduler.rs:2282-2322 | w25-sched-idle | MERGED @b18eb0a2f |
| F-SCHED-3 | P2 | migration deadline measured in aggregate cross-CPU timer ticks (MIGRATION_EPOCH), not monotonic time | kernel/src/sched/scheduler.rs:471,1187-1193,2255-2270,1297-1350 | -- | BENIGN (ruling 2026-10-08): contract is a bounded-handoff budget, not real-time (in-source comment: 'not wall-clock time, no ABI meaning'); aggregate ticks only TIGHTEN the bound -- rollback earlier, never later; any CPU sweeps all expired migrations so a stalled source tick cannot strand a handoff. Hardening note: effective bound scales ~128/N_cpus; optional re-scale of MIGRATION_TIMEOUT_TICKS if CPU count grows |

## Arch / exceptions (audit 2026-10-08, 3 findings — verified)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-ARCH-A1 | P1c | usercopy_redirect_target matches ANY CPU's armed window, no execution-context binding | kernel/src/arch/x86_64/interrupts.rs:305-330,388-402,471-488 | unassigned | BENIGN (recover_rip is constant 0x1000 on all CPUs; RIP gate confines matches to copy contexts — keep as hardening note) |
| F-ARCH-A2 | P2 | #GP diagnostic stack dump dereferences rsp-derived addrs with only higher-half numeric check -> secondary exception | kernel/src/arch/x86_64/interrupts.rs:423-431 | w25-arch-diag | MERGED @c2a9b7380 |
| F-ARCH-A3 | P2 | NMI/#DF handlers use normal serial_println (lock-held) -> diagnostic deadlock | kernel/src/arch/x86_64/interrupts.rs:78-84,229-249,572-577 | w25-arch-diag | MERGED @c2a9b7380 |

## Boot / loader / spawn (audit 2026-10-08, 6 findings — verified)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-BOOT-1 | P1 | bootloader copies kernel over pages whose AllocateType::Address reservation failed | bootloader/src/main.rs:117-141 | w25-loader-harden | MERGED @27978c05b — REGRESSION healed: deposit was foreign-owned (242 ACPI_NVS + 533 BOOT_SVC_DATA), relocatable deposit merged @03fc8a1f0 + sibling-pin heals @d3a373a96 |
| F-ELF-1 | P1 | PT_LOAD unaligned p_vaddr: `page_vaddr - p_vaddr` underflows -> wrong bytes copied silently (or panic) | init/src/loader.rs:4287-4307 | w25-loader-harden | MERGED @27978c05b |
| F-SPAWN-1 | P1 | PayloadStage::Failed still reaches tcb_start ("domain runs payload-less") | init/src/loader.rs:4812-4879 | w25-loader-harden | MERGED @27978c05b |
| F-SPAWN-2 | P1 | spawn_unwind does not undo payload transfer / PAYLOAD_INFO_FRAME / PAYLOAD_HDR_FRAME slots | init/src/loader.rs:3737-3906 | w25-loader-harden | MERGED @27978c05b |
| F-TAR-1 | P2 | TAR parser unchecked arithmetic (offset+512, data_start+size, result<<3) -> panic/wrap on malformed | init/src/tar.rs:14-113 | w25-loader-harden | MERGED @27978c05b |
| F-VIRTIO-1 | P2 | spawn_virtio_driver early returns without unwind (VSpace/TCB/CNode/frames leak) | init/src/loader.rs:183-451 | w25-loader-harden | MERGED @27978c05b |

## VMX / guest world-switch (audit round 2, verified)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-VMX-01 | P1 | EPT/NPT unmap on live GuestMemory issues no INVEPT/invalidation — cached guest translations survive unmap | kernel/src/vm.rs:1360-1445 (caller, no flush); kernel/src/arch/x86_64/vmx.rs:877-985 (unmap_4k/unmap_leaf, no INVEPT); svm.rs:495/632 (NPT same class) | w25-vmx-ept | MERGED @6e33e93c5 |
| F-VMX-02 | P1 | emulate_cr0_write sets EFER.LMA from CR0.PG alone, no LME check -> architecturally illegal guest state | kernel/src/arch/x86_64/vmx.rs:2543-2552 | w25-vmx-ept | MERGED @6e33e93c5 |

## VirtIO round-2 audit (verified — honest negative)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| V-01 | P2 | = F-DMA-6 (single diagnostic window vs multiple DMA maps) | kernel/src/virtio/handoff.rs:350-391 | w25-dma-record | MERGED @af8573251 (dup of F-DMA-6) |
| V-02 | cond | Revoke path skips revoke_domain_mappings when iommu_domain == None | kernel/src/virtio/handoff.rs:518-535 | -- | CONDITIONAL-BENIGN (ruling 2026-10-08): disarm takes iommu_domain first (handoff.rs:500-503), so None at revoke means no live domain attached; deterministic fault probe still gates evidence |
| V-03 | P3 | setup_queue enable-bit written before notify_off read -- read-fail leaves queue armed under Err return | kernel/src/virtio/transport.rs:386-404 | w25-v03-virtio-enable | MERGED @266f8231a -- ruling 2026-10-08: earlier partial writes are inert while enable==0, but enable-then-read-fail is the armed-under-Err window; fix = on Err after enable write, best-effort enable=0 write before return |

## Syscall marshal (round 2, verified)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-SYS-POLICY-02 | P2 | SYS_POLICY_INJECT commits budget/period/remaining then set_thread_priority()? can fail -> partial commit | kernel/src/syscall/mod.rs:9163-9176 | w25-sched-idle | MERGED @b18eb0a2f |

## PMM / CDT (round 2, verified)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-OWN-01 | P1 | = F-DMA-4 (identical site + shared-teardown pattern at space.rs:10785-10808) | kernel/src/cap/space.rs:5685-5718,10785-10808 | w25-dma-atomicity | MERGED @715117087 (dup of F-DMA-4) |
| PMM-note | P2 | PMM.free validates allocated-bit but not original allocation order; PTE/SLPT refs not PMM-tracked | kernel/src/mm/pmm.rs:975-1044 | unassigned | HARDENING NOTE |

## IRQ / IPI round-2 (verified — all triangulation dups)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-INT-01 | P1 | = F-SCHED-1 | scheduler.rs:4920-4965 | w25-sched-idle | MERGED @b18eb0a2f |
| F-INT-02 | P1 | = F-SCHED-2 | scheduler.rs:2290-2330 | w25-sched-idle | MERGED @b18eb0a2f |
| F-INT-03 | P1 | = F-ARCH-A3 (+ MCE :572-577 same class, already in arch-diag brief) | interrupts.rs:78-84 | w25-arch-diag | MERGED @c2a9b7380 |

## VFS core (round 2, verified — all in mock backend + server)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-VFS-1 | P2 | rename within full dir rejected: check_dir_has_room runs before removing source entry even when same-dir | crates/veridian-vfs-core/src/fs_mock.rs:799-856 | w25-vfs-mock | MERGED @79ab1b925 |
| F-VFS-2 | P2 | write_data allocates+associates data slot before FileTooLarge check -> slot leaked on refused write | crates/veridian-vfs-core/src/fs_mock.rs:643-670 | w25-vfs-mock | MERGED @79ab1b925 |
| F-VFS-3 | P2 | cross-mount rename checks only driver_id, not mount identity | crates/veridian-vfs-core/src/server.rs:4818-4827 | w25-vfs-mock | MERGED @79ab1b925 |
| F-VFS-4 | P2 | normalize strips trailing slash; handle_open loses requires-directory semantics | crates/veridian-vfs-core/src/path.rs:340-405; server.rs:3934-3950 | w25-vfs-mock | MERGED @79ab1b925 |

## TCB state machine (round 2, verified)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-TCB-DEEP-1 | P1 | wake_reply_waiters_of collects idx-only woken list; unblock_thread rechecks state+dying but not generation -> stale wake on recycled slot | kernel/src/sched/scheduler.rs:3138-3175,3266-3303,4717 | w25-ipc-signal-gen | MERGED @af9a99a1d |


## Mega-audit SYS2 (syscall dispatcher, verified -- 93-door contract ledger)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-SYS2-1 | P1 | SYS_TCB_SUSPEND unlinks target from IPC queues BEFORE fallible suspend_thread; idx-only unlink also ignores generation -> orphaned blocked waiter + incarnation race | kernel/src/syscall/mod.rs:3077-3087 | w25-sys2-atomicity | MERGED (PR #710 @574e8cf58) |
| F-SYS2-2 | P1 | last-binder scan and destroy_vspace NOT atomic vs SYS_TCB_CONFIGURE binding an inactive TCB into the dying VSpace -> dangling CR3 root; NOTE: code already documents this residual (28.8 comment) -- auditor confirmed real mechanism behind disclosed gap | kernel/src/syscall/mod.rs:2528-2564,3238-3358 | w25-sys2-vspace | MERGED (PR #711 @d9f4bed9e) |
| F-SYS2-3 | P1 | SYS_VSPACE_CREATE: register_created_vspace None (128-slot registry full or tombstone) returns u64::MAX WITHOUT reclaiming the just-allocated PML4/page tables -> user-triggerable physmem leak | kernel/src/syscall/mod.rs:4184-4200 | w25-sys2-vspace | MERGED (PR #711 @d9f4bed9e) |
| F-SYS2-4 | P1 | create_new_vspace telemetry map .expect() panics on page-table OOM or failed shootdown -> user-triggerable kernel panic under memory pressure | kernel/src/mm/vmm.rs:1816-1820 | w25-sys2-vspace | MERGED (PR #711 @d9f4bed9e) |
| F-SYS2-5 | P1 | ~13 IPC delivery paths commit generation-checked then wake via index-only unblock_thread; unblock_thread_if_generation exists but unused there -> stale wake on recycled TCB slot (broader syscall-side family of the F-IPC-1/F-TCB-DEEP-1 class) | kernel/src/syscall/mod.rs:886,1020,1066,1119,1137,1158,1554,1626,1673,1715 et al; kernel/src/sched/scheduler.rs:3315-3326 | w25-sys2-atomicity | MERGED (PR #710 @574e8cf58) |
| F-SYS2-6 | P1 | SYS_VSPACE_MAP_ANON frees the data frame on ANY map_page Err including the unproven-shootdown case (remote CPU may cache V->P) -> stale-translation frame reuse; VM analogue of the fixed DMA-residue class | kernel/src/syscall/mod.rs:6579-6590 | w25-sys2-atomicity | MERGED (PR #710 @574e8cf58) |


## Ultra-mega audit PU (panic + unsafe sweep, verified -- lexical scan complete 250 files / 2555 panic matches / 656 unsafe blocks; semantic classification partial)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-PU-1 | P1 | create_new_vspace telemetry .expect() user-panic | kernel/src/mm/vmm.rs:1767-1821 | w25-sys2-vspace | MERGED (dup of F-SYS2-4 -- closed by PR #711) |
| F-PU-2 | P1 | #GP/#PF handlers mutate InterruptFrame.rip via *const->*mut cast on a live shared &InterruptFrame -- stacked-borrows UB (the SAFETY comment claims byte-ownership, but the shared ref is live at the write) | kernel/src/arch/x86_64/interrupts.rs:437-438,513-514 | w25-ucv-aliasing | MERGED (PR #712 @4c1ac8792) |
| F-PU-3 | P1 | usercopy_redirect_target scans ALL 4 CPUs' CPU_LOCAL recovery fields through a shared ref to `static mut` while copy routines publish recover_rip/start/end as 3 separate GS stores -- cross-core data race + torn-record read (the F-ARCH-1-6 comment documents WHY it scans all CPUs; the unsynchronized representation is the defect) | kernel/src/arch/x86_64/interrupts.rs:354-369 + kernel/src/mm/usercopy.rs:70-113,139-178 + kernel/src/arch/x86_64/syscall.rs:219-239 | w25-ucv-aliasing | MERGED (PR #712 @4c1ac8792) |
| F-PU-4 | P1 | table_at manufactures &'static mut PageTable from a raw phys ptr for READ-ONLY inspect_page walks without PAGE_TABLE_EDIT_LOCK -- concurrent walks produce overlapping &mut to the same table (aliasing violation; reads-only but UB in the model) | kernel/src/mm/vmm.rs:582-591,1494,1506,1532,1558 | w25-ucv-aliasing | MERGED (PR #712 @4c1ac8792) |
| F-PU-5 | P2 | broker revoke_device drops armed DropBomb session on find_index error -> panic instead of error return (mismatched-session path unverified) | kernel/src/platform/broker/broker.rs:563-586 + session.rs:38-43 | w25-broker-dropbomb | MERGED (PR #713) — ruling held: panic-on-error-arm is a defect regardless of reachability (F-SYS2-4 precedent); fix = disarm before every error return between arm and commit |
| F-PU-6 | P2 | VMRESUME internal resume panics via vmresume_failed() (guest-to-invalid-VMCS transition unproven) | kernel/src/arch/x86_64/vmx.rs:1848-1915,1963-1972 | -- | CONDITIONAL-BENIGN (ruling 2026-10-08): panic after own VMCS write is an honest cannot-recover invariant; guest-corrupts-VMCS path unproven — kept as hardening note |


## Hostile-review defect pins — rev-w25-corr-vu (PR #717 merged @978a5a7e5)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-CVU-REV-1 | n | doc kernel-PML4 writer class under-enumerates: map_mmio_region (vmm.rs:262), rollback_mmio_installs (:330), ecam.rs:332/:344 twin, VMM self-test :1986-2057 -- "writers are VMM.lock() callers of the *_no_flush twins" is false as stated | kernel/src/mm/vmm.rs doc; kernel/src/platform/ecam.rs:332,344 | corr-w25-corr-vu | MERGED #722 |
| F-CVU-REV-2 | n | alloc_zeroed_table:1791 `.expect` still door-reachable via telemetry map_page -> map_page_install -> alloc_table_journaled chain (F-SYS2-4 heal removed one caller, not the site) | kernel/src/mm/vmm.rs:1791 + map_page_install path | corr-w25-corr-vu | MERGED #722 |
| F-CVU-REV-3 | n | usercopy confirm stabilizes recover only: same-fn disarm+rearm ABA tears bounds to (0,E) -> phantom [0,E) redirect window; needs triple-compare or seq/epoch cell | kernel/src/arch/x86_64/interrupts.rs usercopy_redirect_target + usercopy.rs | corr-w25-corr-vu | MERGED #722 |

## Hostile-review defect pins — rev-w25-broker-dropbomb (PR #719 merged @74fc9e458)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-BDB-REV-1 | n | defect pin needles `bomb:session.bomb,` in bind_driver-named window where the literal only lands in activate_* sites (:506/:545) -- bind's real carry is `Ok(session.transition(driver))` session.rs:102; pin-file heal only, no production edit | kernel/tests/r01a-host/src/r_fix_w25_broker_dropbomb.rs (fix_pu5_sibling_consumers_clean window) <!-- integrator heal: site cell re-anchored to the pin's true file (F-M26-1, verbatim-admit-drift) --> | corr-w25-broker-dropbomb | MERGED #720 |

## Internal mega-audit MG2 (w25-audit-mega2, PR #716 merged @a3a9b76ed -- 10,479 sites / 21 classes, every site classified, pinned @1f5e79d42)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-MG2-1 | P2 | `panic!("vmresume_failed")` door-reachable via SYS_VCPU_RUN; missing link = user-influenceable VMCS state passing host validation yet rejected by hardware VM-entry (SUSPECT, unproven) | kernel/src/arch/x86_64/vmx.rs:1971 | -- | CONDITIONAL-BENIGN (dup of F-PU-6 class -- same site family, same ruling) |
| F-MG2-2 | P3 | 147 `unsafe` blocks without SAFETY comments -- all the object-pointer-reborrow pattern (sound, per-site verified, undocumented) | kernel/src (147 sites, doc lists each) | corr-w25-audit-mega2 | MERGED #721 |
| F-MG2-3 | P3 | `alloc_slot().expect` panic-on-exhaustion in raw `create_*_thread` -- boot-only callers today; the door path uses managed ok_or correctly | kernel/src (thread alloc sites) | corr-w25-audit-mega2 | MERGED #721 |
| F-MG2-4 | P3 | release-inert `debug_assert!` on door-adjacent invariants (release build drops the check) | kernel/src (door-adjacent sites) | -- | RECORDS (hardening note; debug_assert is by-design inert -- no lane) |
| F-MG2-5 | P3 | carried-site overlap note: F-SYS2/F-PU sites re-classified under post-ruling invariants | -- | -- | RECORDS (bookkeeping note) |

## rev-w25-audit-mega2 findings (PR #723, hostile re-verification of the mega2 audit)

| F-MG2-REV-1 | C | mega2 audit doc labels mm/vmm.rs:1820 telemetry `.expect` BOOT-ONLY while create_new_vspace is door-called (SYS_VSPACE_CREATE :4183, consumer.rs:536) -- user-reachable panic mislabeled at the pin (the SITE itself is F-SYS2-4, healed by PR #711; the finding is the doc's wrong classification + "0 CONFIRMED-USER-PANIC" claim) | docs/tracku/AUDIT_MEGA2.md site table | corr-w25-mega2-rev | MERGED #729 |
| F-MG2-REV-2 | M | TEST-SCOPE misapplied to 106 rows inside `#[cfg(not(test))]`/`all(not(test),..)`/`any(feature,test)` production-satisfiable code (cap/space dma-domain + sharedframe fns, ecam phys accessors, iommu, abi) -- 106 sites skipped semantic review | docs/tracku/AUDIT_MEGA2.md | corr-w25-mega2-rev | MERGED #729 |
| F-MG2-REV-3 | M | BOOT-ONLY misapplied to 54 rows -- 9 runtime fns (record_syscall at the door, PF/timer ISRs, sched) + 45 cfg(test) helper-fn rows with fabricated boot basis | docs/tracku/AUDIT_MEGA2.md | corr-w25-mega2-rev | MERGED #729 |
| F-MG2-REV-4 | m | site-line drift ~5% rows +/-1..3 (preview line vs actual site) | docs/tracku/AUDIT_MEGA2.md | corr-w25-mega2-rev | MERGED #729 |
| F-MG2-REV-5 | n | uncommented-unsafe count 147 vs independent recount 143 + per-fn verdict inconsistency + 166,284 vs 166,286 line total | docs/tracku/AUDIT_MEGA2.md | corr-w25-mega2-rev | MERGED #729 |

## w25-audit-virtio-dev findings (PR #724, VMM virtio emulation surface audit)

| F-VD-1 | P3 | `SPEC_MAX_TOTAL_BYTES` (1<<32) declared in vmm_smoke virtio queue.rs but never enforced -- walk_chain accumulates to ~2^47; used.len truncates u64->u32 (blk.rs:599, net.rs:565). Accounting-only, no memory safety; kernel chain.rs:255 enforces the bound -- VMM mirror is the gap | vmm_smoke/src/virtio/queue.rs:55,171,755-757,832-834 | fix-w25-virtio-dev | MERGED #727 |
| F-VD-2 | P3 | MMIO emulation applies device effect before retire commit (linux_leg.rs:2914-2984): Write/Rmw/Xchg arms call dev.write() then w11_write_gpr + vcpu_reg_write RIP; failed writeback re-faults+replays -> Rmw/Xchg double-apply. Missing link: no guest-controlled input reaches the writeback calls -- SUSPECT | vmm_smoke/src/linux_leg.rs:2880-2990 | fix-w25-virtio-dev | MERGED #727 (SUSPECT closed: retire-commits-before-effect landed) |
| F-VD-3 | n | virtio-console service_rx early-outs on rx_len()==0 before checking queue engine exists (console.rs:370-372) vs net's opposite order (net.rs:493-499) -- doorbell NPF on unconfigured RX queue silently ignored instead of NotifyUnconfiguredQueue + NEEDS_RESET. Benign inconsistency | vmm_smoke console.rs:370-372 vs net.rs:493-499 | fix-w25-virtio-dev | MERGED #727 |
| F-VD-4 | n | msix_decide gates MSI-X on enable+MEM decode+nonzero table but NOT PCI_COMMAND.BUS_MASTER -- delivers interrupts to guest that cleared BME (spec deviation, informational) | vmm_smoke pci.rs msix_decide | fix-w25-virtio-dev | MERGED #727 |

## w25-audit-capspace findings (PR #728 -- integrator-verified 3/3)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-CS-1 | n | `cdt::alloc_node` pops free_head and advances before the NODE_GEN_RETIRED check returns None outright -- one spurious alloc failure while free nodes queue behind (needs generation u32::MAX; practically unreachable) | kernel/src/cap/cdt.rs:402-420 | fix-w25-capspace | MERGED (PR #731) |
| F-CS-2 | n | `insert_cap_slot` mints the CDT root edge (ensure_root_cdt_node) before `cnode.insert` errs-able point; `move_cap_between_slots` removes source before dest insert -- edge leak / cap loss if insert ever errs (latent: Err arms unreachable behind pre-checks) | kernel/src/cap/space.rs:2531-2533 + move_cap_between_slots | fix-w25-capspace | MERGED (PR #731, latent) |
| F-CS-3 | n | `frame.dma_ref_count` saturating asymmetry: increment `checked_add(1).unwrap_or(u32::MAX)` vs decrement `saturating_sub(1)` -- saturated count never reaches 0 (retention-safe direction; ~4e9 maps to reach) -- SUSPECT | kernel/src/cap/space.rs:5659 vs :5753,:5846,:10889,:17009 | fix-w25-capspace | MERGED (PR #731, SUSPECT) |

## w25-audit-loader findings (PR #733 -- integrator-verified 5/5 via defect pins green at tip)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-LD-1 | n (P3) | `spawn_user_process` initramfs map leg: `(size + PAGE_SIZE-1)/PAGE_SIZE` usize wrap + unbounded `.expect` map loop over BootInfo-declared `initramfs_size` | kernel/src/loader/mod.rs:187,192-208 | fix-w25-loader | MERGED (PR #735) |
| F-LD-2 | n (P3) | initramfs + inventory user maps R+X (`PRESENT\|USER`, no `NO_EXECUTE`) vs tree's own n-WAVE5-4 NX convention | loader/mod.rs:192, inventory.rs:45-46 | fix-w25-loader | MERGED (PR #735) |
| F-LD-3 | n (P4) | `spawn_component` passes page-aligned `STACK_TOP` verbatim as initial RSP vs roottask path's `stack_top.0 - 8` ABI fix | component/consumer.rs:655 vs loader/mod.rs:259 | fix-w25-loader | MERGED (PR #735) |
| F-LD-4 | n (P4) | page-granular `e_entry` check accepts entries into NX/W pages or alignment slack; `p_flags=0` PT_LOAD widened to readable | loader/elf.rs:405-424,113-127 | fix-w25-loader | MERGED (PR #735) |
| F-LD-5 | n | `.expect` panic-on-alloc sites inside `load_elf` reachable on unauthenticated initrd bytes | loader/elf.rs:329,347,360 | fix-w25-loader | MERGED (PR #735, SUSPECT) |

## rev-w25-heal-ambient20 findings (PR #730 -- integrator-verified via defect pins red at tip)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-HA20-1 | n | merge-base re-anchors pin live-resolving asserts (`merge_base()==MERGE_BASE`) to the heal fork tip `0e07b96d4` -- born red at merge, self-expiring; durable frozen-endpoint assert existed (`merge-base bae339c7d 59ce97049` = bae339c7d) | pidfd pin file (r_corr_w25_pidfd.rs :365 window) + sibling re-anchor site | corr-w25-heal-ambient20-rev | MERGED (PR #732) |
| F-HA20-2 | n | MODS admit `r_w25_heal_ambient20` seated after `r_w25_heal_mechanical` though ambient20 < mechanical -- "admitted sorted" arm comment falsified on bytes | kernel/tests/r01a-host/src/lib.rs MODS block | corr-w25-heal-ambient20-rev | MERGED (PR #732) |
| F-HA20-3 | nn | fold class partition "17 verbatim + 1 merge-base + 2 ledger" -- true partition 16+2+2 (pidfd's red was merge-base-drift) | docs/tracku/AMBIENT_RED.md addendum fold text | corr-w25-heal-ambient20-rev | MERGED (PR #732) |
| F-HA20-4 | nn | deleted 20-row addendum per-row failure sites live only in git history at 7c88d58f1^1 -- heal log never carried them forward | HEAL_AMBIENT20_LOG.md | corr-w25-heal-ambient20-rev | MERGED (PR #732) |

## rev-w25-virtio-dev findings (hostile re-verification of the F-VD fix chain; verdict CLEAN, all n)

| F-VR-1 | n | durable records restate the fix pin count as "8": FIX_W25_VIRTIO_DEV.md gates "PASS (8/8)", TRACK-U `| w25-virtio-dev |` row "8 tests"/"(8/8)", fix commit subject "8 finding/re-derivation + 3 frozen-window pins" -- the module carries 10 tests (own-pins.log + sidecar honest at 10). Verdict-neutral stale restatement | docs/tracku/FIX_W25_VIRTIO_DEV.md gates section; TRACK-U `| w25-virtio-dev |` row | corr-w25-virtio-dev-rev | MERGED (PR #738) |
| F-VR-2 | n | F-VD-2's site cell names `kernel/src/boot/linux_leg.rs:2880-2990` -- a path that does not exist (real file vmm_smoke/src/linux_leg.rs; fix doc/sidecar disclose the drift but the cell was never re-anchored). F-M26-1 class | docs/tracku/AUDIT_FINDINGS.md F-VD-2 row | corr-w25-virtio-dev-rev | MERGED (PR #738) |
| F-VR-3 | n | re-aimed F-VD-4 audit-pin assert needles the bare token `BUS_MASTER`; the gate's own `//` comment (pci.rs:1467-1469) carries the word inside the pinned window so the assert is satisfiable by comment alone -- weaker than the "gates" claim; the conjunct itself is covered only by the fix pin's `PCI_COMMAND_BUS_MASTER == 0` needle | kernel/tests/r01a-host/src/r_audit_virtio_dev.rs defect_state_pins | corr-w25-virtio-dev-rev | MERGED (PR #738) |
| F-VR-4 | n | re-aimed F-VD-1 audit-pin assert is presence-only (`contains`) though its comment claims "both chain-walk legs" -- a one-leg heal/regression is invisible; two-site coverage lives only in the fix pin's `count() == 2` | kernel/tests/r01a-host/src/r_audit_virtio_dev.rs defect_state_pins | corr-w25-virtio-dev-rev | MERGED (PR #738) |
| F-VR-5 | n | residual effect-before-retire family in the PIO `in` leg: consuming device reads (uart_rx.reg_read RBR drain :22875, pit/pit2/rtc/pic reads, w11_cf8.read :23053, virtio io_read sites :23209/:23237/:23264/:23298 whose pci.rs:1035-1038 ISR touch is read-to-clear) commit device state before the fallible `vcpu_reg_write(RAX)` retire :23332 -- a failed writeback replays `in` and drops the consumed state; the audit's interception-layer "else clean" claim missed the read-side mirror of F-VD-2. Same unproven-trigger caveat (no observed writeback failure) | vmm_smoke/src/linux_leg.rs:22875-23332 + vmm_smoke/src/virtio/pci.rs:1035-1038 | corr-w25-virtio-dev-rev | MERGED (PR #738) |

## rev-w25-fix-loader findings (hostile re-verification of the F-LD fix chain; verdict CLEAN, all n)

| F-LDR-1 | n | `docs/ring0/R0_14_TCB_STATEMENT.md` cluster cells `loader/` (931) + `component/` (18,050) were not re-aimed under this chain -- live recounts are 1,027/18,053, the +99 the total row's own re-aim comment claims applied only to the total cell (167,319, live-true); ambient pre-existing staleness in sibling cells disclosed in the rev doc, not charged | docs/ring0/R0_14_TCB_STATEMENT.md cluster table (loader/, component/ rows) | healed inline post-#741 by integrator | MERGED |
| F-LDR-2 | n | F-LD-4/F-LD-5 site cells name `component/elf.rs` -- a path that never existed at any revision (real file `kernel/src/loader/elf.rs`; audit doc `w25-loader.md` names it correctly, only the ledger cells drifted). F-VR-2/F-M26-1 class | docs/tracku/AUDIT_FINDINGS.md F-LD-4/F-LD-5 rows | healed inline post-#741 by integrator | MERGED |

## rev-w25-fix-loader-spawn findings (hostile re-verification of the F-LS fix chain; verdict CLEAN, all n)

| F-LSR-1 | n | `docs/ring0/R0_14_TCB_STATEMENT.md` total cell reads 170,969 but live `dir_loc("kernel/src")` recount is 170,970 -- the fault-entry merge's re-aim under-counted by one (unterminated-file edge, same miss class as w25-audit-fault-entry's 169_157/169_158); the audit pin's own `dir_loc` 170,970 assert is live-true, so the doc cell is the stale side | docs/ring0/R0_14_TCB_STATEMENT.md **total** row | corr-w25-lsr-doccell | MERGED |

## Prior kernel-defect queue (closed)

F-CFG-8 (capability-scan bound) — MERGED @2dcf8d5df · F-INJ-2/3/4 (event injection) — MERGED @7db54d663 · F-ENUM-6 (x2APIC VERSION read-only) — MERGED @4e5512139 · F-TMR-6 — closed previously.

## Resolution protocol

### rev-w25-fix-capspace (PR #736) -- hostile review of fix-w25-capspace: REVISE 0C/0M/0m/2n/3nn

| id | sev | finding | site | fix lane | status |
|----|-----|---------|------|----------|--------|
| F-CFX-REV-1 | n | F-CS-3 space.rs comments claim saturating refcount is fail-CLOSED "retained forever" -- mechanically inverted (saturating_sub unwinds to 0; stored MAX under-counts -> 0 early -> premature reclaim = fail-OPEN; true property is never-wrap only) | kernel/src/cap/space.rs:5676-5681,5837-5840,8713-8714 | corr-w25-fix-capspace-rev | MERGED (PR #739) |
| F-CFX-REV-2 | n | integrator heal 1054b35f2 re-aim coverage incomplete: 4 sibling/own pins still bind healed-away literals (r_fix_w25_capspace::fix_audit_pin_untouched_and_flips pre-heal needles; r39_2_audit parity cite; r39_2_corr checked_add needle; r_cnode_rev1 pre-heal insert shape) | kernel/tests/r01a-host/src/r_fix_w25_capspace.rs:395-440, r39_2_audit.rs:114, r39_2_corr.rs:153, r_cnode_rev1.rs:207 | corr-w25-fix-capspace-rev | MERGED (PR #739) |
| F-CFX-REV-3 | nn | F-CS-1 defect premise vacuous: no path queues a NODE_GEN_RETIRED node on the free list (free RETIRED arm never pushes; alloc pops only gen<MAX; init runs once at boot pre-retirement) -- skip loop is honest dead-code hardening but comment claims reachable premise; audit F-CS-1 severity overstated | kernel/src/cap/cdt.rs:408-417,432-442,456-468,151-170 | corr-w25-fix-capspace-rev | MERGED (PR #739) |
| F-CFX-REV-4 | nn | retired-ghost accounting asymmetric: parked retired node stays allocated+counted while freed retired node un-counts (available() overstates arena) -- convention split should align to park's keep-counted | kernel/src/cap/cdt.rs:413-416 vs 458-468 | corr-w25-fix-capspace-rev | MERGED (PR #739) |
| F-CFX-REV-5 | nn | TRACK-U `| w25-capspace |` row claims pin has "9 tests" -- r_fix_w25_capspace carries 11 #[test] fns | TRACK-U-NATIVE-USERLAND.md row `| w25-capspace |` | corr-w25-fix-capspace-rev | MERGED (PR #739) |

- Integrator updates Status on each merge: IN-LANE at dispatch, MERGED with the merge SHA at landing.
- CONDITIONAL findings get an architect ruling recorded here before a fix lane is dispatched.
- BENIGN findings stay listed (evidence recorded) but consume no lane capacity.
- New audit reports append new sections; IDs never recycle.

### audit-merge-28 (PR #740)

Hostile-quality window audit, verdict 0c/0M/0m/4n -- all n-class record observations, no integrator defect.

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-AM28-1 | n | gap merges `d204f87c7`/`62d4475e9`/`1e6bee0e8` (+ spine `5d2b61e44`/`0f28ff9fa`) landed between m27's audited tip and landing -- bound-construction exclusion, covered by no merge-fidelity audit | git log first-parent 8d5a223d3..db4e6ccf0 | -- | RULED (record observation; bound closed by next audit's bound) |
| F-AM28-2 | n | ambient verbatim-admit-drift on m27/m26 re-anchored literals (integrator-owned perpetual class; records lanes do not re-anchor sibling pins) | r_audit_merge27_w1.rs / r_audit_merge26_w1.rs | integrator | RESOLVED (re-anchored post-#738/#739/#740) |
| F-AM28-3 | n | `cdea0c5a8` single-parent commit titled "Merge ... follow-up" -- --merges correctly excludes it; naming nit | git log | -- | RULED (naming nit; honest heal) |
| F-AM28-4 | n | `| audit-merge-27-w1 |` TRACK-U row claims "9 tests"; module carries 10 #[test] fns -- same restatement class as F-CFX-REV-5 | TRACK-U-NATIVE-USERLAND.md:1596 | integrator | MERGED (healed inline post-#740; m28 pin re-aimed) |

### audit-pio-effects (PR #742)

Effect-before-retire interception audit across every VMM interception leg (`vmm_smoke/src/linux_leg.rs` + `virtio/*` + `boot/*` device surfaces), verdict 0C/0M/0m/6n. F-VR-5/F-VD-2 ordering heads verified healed at pin `42083ca8f`. All n-class records -- no door-reachable production defect.

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-PE-1 | n | journal consult unreachable under break-on-writeback-failure -- replay cannot re-present; lost reply not re-drain (defense-in-depth correct) | vmm_smoke/src/linux_leg.rs:23367 | -- | RULED (record) |
| F-PE-2 | n | `efer = p1` shadow commits before `vcpu_sreg_write(EFER)` -- refusal diverges shadow rdmsr | linux_leg.rs:23440,23493 | -- | OPEN (record) |
| F-PE-3 | n | fs_base/gs_base shadows commit with `let _`-discarded sreg writes -- silent divergence | linux_leg.rs:23459-23466 | -- | OPEN (record) |
| F-PE-4 | n | HALT wake arm drains pit2 irq0 + credit + pic.raise_line before vm_inject_interrupt gate -- refused inject diverges tick accounting | linux_leg.rs:24526-24563 | -- | OPEN (record) |
| F-PE-5 | n | rdmsr two-step retire: RAX write commits before fallible RDX write | linux_leg.rs:23501-23521 | -- | OPEN (record) |
| F-PE-6 | n | CPUID four-step short-circuit retire -- partial writeback granularity | linux_leg.rs:23390-23393 | -- | OPEN (record) |

### audit-ipc-endpoint (PR #743)

IPC endpoint core audit (queue discipline under destroy/migration, badge integrity, reply ABA, lock ordering, generation machinery). Verdict 0c/0M/1m/3n. Merged heals F-IPC-1/F-TCB-DEEP-1/F-SYS2-1/F-SYS2-5 re-derived TRUE.

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-IE-1 | m | five residual idx-only `unblock_thread(` arms on SignalDelivery/commit-consumer paths -- destructure `..` past a generation the machinery already resolved; `alloc_slot` not CAP-serialized so remote delete+spawn in the gap lands stamp+wake on fresh incarnation | abi.rs:1317, abi.rs:1327, interrupts.rs:852, space.rs:6517, space.rs:6525 | w25-fix-ipc-signal-wake | MERGED (PR #747) |
| F-IE-2 | n | `reply_owed` unconditional overwrite -- silent orphan (seL4-faithful shape) | ipc endpoint core | -- | RULED (record; contract shape) |
| F-IE-3 | n | `Notification::signal()` drops the popped generation (latent) | ipc endpoint core | -- | OPEN (record) |
| F-IE-4 | n | reclaim wake `space.rs:1615` idx-only -- verified safe-by-lifecycle | kernel/src/cap/space.rs:1615 | -- | RULED (record; lifecycle-closed) |

### audit-merge-29 (PR #744)

Window audit cdea0c5a8..42083ca8f, verdict 0c/0M/0m/4n -- all three merges byte-honest re-derived.

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-AM29-1 | n | bound construction closes the F-AM28-1 gap class | audit doc | -- | RULED (record) |
| F-AM29-2 | n | ambient verbatim-admit-drift on sibling literals (+1/+1/+3 via own admits) | merge-audit family pins | integrator | RESOLVED (re-anchored post-#744) |
| F-AM29-3 | n | `d21471248` subject-only merge message vs junction-disclosure convention (vacuous -- byte-exact union) | git log | -- | RULED (record; convention gap acknowledged) |
| F-AM29-4 | n | dispatch expected-list sampled 4/7 window commits | audit doc | -- | RULED (record) |

### audit-untyped-retype (PR #745)

Retype transaction audit (`SYS_RETYPE` -> `retype_into_slot` -> `untyped.retype` -> `retype_alloc` -> CDT edge -> `insert_cap_slot`), 10 files / 5,909 lines. Verdict 0C/1M/1m/5n. Watermark abort atomicity, CDT edge ordering, CAP_SPACE revoke serialization, gen-exact ParentRef, door bounds all checked clean.

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-UR-1 | M | carved phys reaches userspace unscrubbed -- `untyped.retype` is pure accounting (zero `write_bytes`), Frame arm mints bare `phys_base`, `SYS_FRAME_MAP` installs it raw, PMM never scrubs on alloc/free. `SYS_VSPACE_MAP_ANON` zeroes the identical hazard (F-22-13) -- retype is the unpatched sibling; any untyped-cap holder can read recycled phys contents | kernel/src/cap/untyped.rs:161-206, kernel/src/syscall/mod.rs:1898-2006 | w25-fix-untyped-retype | MERGED (PR #748) |
| F-UR-2 | m | per-domain bound is untyped bytes while objects land in the single global CAP_SPACE registries (256 ep/notif/cnode/tcb): ~16 KiB of a 4 MiB bootstrap untyped fills the endpoint table -> cross-domain object-creation DoS, no per-domain quota | kernel/src/cap/space.rs:202-209 | w25-fix-untyped-retype | MERGED (PR #748) |
| F-UR-3 | n | inverted non-RAM refusal message | untyped.rs:3091 | w25-fix-untyped-retype | MERGED (PR #748) |
| F-UR-4 | n | slot-20/21 foreign untypeds lack overlap check (conditional double IoMem ownership) | untyped.rs slot table | w25-fix-untyped-retype | MERGED (PR #748) |
| F-UR-5 | n | `UntypedMemory::new` order guess `saturating_sub(12)` | untyped.rs | -- | MERGED (PR #748) |
| F-UR-6 | n | undeclared foreign untyped reaches kernel-local MMIO (`0xFEC00000` fallback = LAPIC) | untyped.rs | w25-fix-untyped-retype | MERGED (PR #748) |
| F-UR-7 | n | stale `MAX_RETYPE_COVERED_DEVICES` comment vs validator `{12,21,30}` | untyped.rs | -- | MERGED (PR #748) |

### audit-pci-config (PR #746)

PCI enumeration + config-space audit (12-file census: pci/* + acpi/{mcfg,dmar,ivrs} + iommu/scope + virtio/{transport,handoff} + platform/interrupt). Verdict 0C/0M/6m/6n + 1 withdrawn (F-PCI-13 self-audit). All capchain walkers verified bounded; source-ids pure BDF encodes.

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-PCI-1 | P1 | BAR-probe restore leg discards every write error (`let _ =` x7): EcamTransient between mask-read and restore leaves BAR at 0xFFFF_FFFF while COMMAND restore re-enables MSE+BME; no restore-incomplete flag | kernel/src/main.rs:1017-1033 | w25-fix-pci-config | MERGED (PR #750) |
| F-PCI-2 | P1 | probe arm loop header-blind: arms 6 BARs + ROM on every DMAR ENDPOINT function with no header_type gate -- on type-1, offsets are bus-number/forwarding regs; fabricated masks decode phantom MmioWindows | kernel/src/main.rs:980-1026 | w25-fix-pci-config | MERGED (PR #750) |
| F-PCI-3 | P1 | authored MMIO windows checked only vs device-record overlaps, never vs physical map/kernel/firmware -- BAR-over-RAM authors a real MmioWindow grant | platform/device_tree.rs author_mmio_window + iommu_wiring.rs author_bar_window | w25-fix-pci-config | MERGED (PR #750) |
| F-PCI-4 | P2 | probe COMMAND RMW covers STATUS high half under RW1C -- parity/abort evidence silently consumed (door path avoids this) | kernel/src/main.rs:965-1031 | w25-fix-pci-config | MERGED (PR #750) |
| F-PCI-5 | P2 | isolation-key derivation trusts device-programmed bytes: bridge_scope_claim resolves subordinate range + walk_upstream picks parent from device-reported regs (emulated-device class) | iommu/intel_vtd.rs:332-370 + pci/capchain.rs:449-571 | w25-fix-pci-config | MERGED (PR #750) |
| F-PCI-6 | P2 | interrupt_msi_bind bounds table_index <= 0x7FF (ABI) but never vs declared vector count -- out-of-table bind mints real IRTE + band slot | kernel/src/cap/space.rs:4783-4786 | w25-fix-pci-config | MERGED (PR #750) |
| F-PCI-7 | n | door walk->write TOCTOU on live chain (bounded blast radius, device owns own bytes) | cap/space.rs:4400-4414 vs pci/ecam.rs:500-544 | -- | RULED (record) |
| F-PCI-8 | n | config_phys never re-bounds device<32/function<8 (latent; every caller bounds upstream) | pci/ecam.rs:288-300 + pci/device.rs | w25-fix-pci-config | MERGED (PR #750) |
| F-PCI-9 | n | decode_claim_target hardcodes segment 0 | cap/space.rs:2131-2146 | -- | RULED (record; coverage limit) |
| F-PCI-10 | n | register_device admits duplicate BDFs; two mint-once latches per physical device (latent, no live trigger) | virtio/handoff.rs:182-197,253-263,332-337 | w25-fix-pci-config | MERGED (PR #750) |
| F-PCI-11 | n | virtio vendor-cap walker spec-lenient (no 0x40..=0xFC/alignment gate; bounded by 48-hop+in-dump) | virtio/transport.rs:158-233 | -- | RULED (record) |
| F-PCI-12 | n | push_device no dedup + 64-device silent drop (latent; fail-closed direction) | pci/topology.rs:25-30 + pci/ecam.rs:63-76 | -- | RULED (record) |
| F-PCI-13 | -- | WITHDRAWN by audit self-audit (R0_14 167,338 cell live-true under wc_loc convention incl. non-UTF-8 kernel/src/test.rs +1) | docs/ring0/R0_14_TCB_STATEMENT.md:530 | -- | WITHDRAWN |

### rev-w25-audit-ipc-endpoint (PR #749)

Hostile re-verification of the audit-ipc-endpoint chain -- CLEAN 0c/0M/0m/1n. Every F-IE site re-read, every census re-derived, merge fidelity verified (kernel/src delta merge->tip: EMPTY).

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-IE-REV-1 | n | audit pin bookkeeping raw END asserts displaced by successor landings (ambient verbatim-admit drift) | r_audit_ipc_endpoint.rs bookkeeping | -- | healed inline post-#749 by integrator (successor_admits hatches) | MERGED |

### rev-w25-fix-ipc-signal-wake (PR #751)

Hostile review of fix-w25-ipc-signal-wake (PR #747, merge 8da266a84) -- MERGE SOUND 0C/0M/0m/2n. F-IE-1 closure verified byte-exact (all 5 arms gen-checked, armed-gated); F-IE-4 ruling verified (reclaim wake sole survivor, kernel-spawned, cap-unreachable). Two n findings on the merge surface itself.

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-ISWR-1 | n | #747 chronological-dedup union dropped ~125 verbatim-identical comment/blank lines (END-decl comment blocks across lanes) + 4 .gitignore lines; dedup UNSAFE for comment/text files | lib.rs END blocks + .gitignore | healed inline post-#751 by integrator (SequenceMatcher union vs P1) | MERGED |
| F-ISWR-2 | n | TimerEvent keyed (vcpu_idx, cycle_deadline) generation-free -- narrow stale-expiry residual: a timer queued pre-reset can fire at post-reset vcpu | kernel/src/sched/timer.rs + vmx run loop | corr-w25-timer-genkey | MERGED @44415e001 |

### audit-component-parser

Component manifest parser/validator audit (32-file deep-walk census 12,346 lines: parse/{parser,error,limits,mod} + validator + validate/* + types/* + consumer + collection + ustar + policy; enumerated-only canonical/lifecycle/update_assessment + residue types, 26 files). Verdict 0C/0M/1m/6n. Grammar verified single-canonical-form; all arithmetic checked; pin integrity end-to-end; partial-consume fail-closed. All findings conditional on the Phase-6 mint being wired.

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-CP-1 | m | only rights gate on the mint path is vacuous: `validate_declared_grants(&parsed, RIGHTS_ALL)` passes parent=0x1F so every closed-class capability request (internet-listen, shared-data RW, exclusive device/compute) passes declaration-time bounding unchecked; latent trap for the future DeriveFrom call site (disclosed F-COMP-1-3) | kernel/src/component/consumer.rs:69,303 + validator.rs:255 | -- | MERGED (PR #756) |
| F-CP-2 | n | `InternalInvariant` sentinel reachable from valid input: V1/V2 manifest or V3 `linux_executable` manifest parses clean then hits InternalInvariant arms in the pin resolver + both consume paths (F-17a residual class) | kernel/src/component/consumer.rs:434,441,754,827 | -- | MERGED (PR #756) |
| F-CP-3 | n | consume-step diagnostics flatten all ~30 ParseError classes to `ManifestTruncated` (incl. InputTooLarge where input is too LONG); post-parse `validate_manifest_version` is a dead gate (parser enforces the same set) | kernel/src/component/consumer.rs:266,274 | -- | MERGED (PR #756) |
| F-CP-4 | n | declared policy surface parsed+validated then discarded: every ComponentEntry gets `CapGrantSet::new()` / `RuntimeSpec::default()` / `IsolationPolicy::new(0)` -- capability_requests and memory/cpu/storage limits have zero effect on the spawned entry | kernel/src/component/consumer.rs:318-320 + types/component_model.rs:19-20 | -- | MERGED (PR #756) |
| F-CP-5 | n | aggregate validators unwired: validate_acyclic (recursive dfs, bounded 32) / name_uniqueness / root_task_uniqueness / memory_quota / ipc_allowlist_consistency exist only in tests; consumer open-codes dedupe+root+count instead -- duplicate-implementation drift surface | kernel/src/component/validator.rs:169,196,214,267,289 vs consumer.rs:833-853 | -- | MERGED (PR #756) |
| F-CP-6 | n | capability_request_to_rights ignores access qualifiers: Listen->R vs Connect->R|W (passive bind gets fewer rights than active dial); Shared==Exclusive->R|W for device+compute; Invoke==Subscribe->R | kernel/src/component/consumer.rs:157-176 | -- | MERGED (PR #756) |
| F-CP-7 | n | ustar find_file early-EoA (first NUL-byte pair) + first-match semantics: crafted initramfs can shadow the pinned member behind a fake-EoA block or front-run a same-named decoy -- both fail closed (InitramfsFileAbsent / HashMismatch), availability-only | kernel/src/component/ustar.rs:43-45,60 | -- | MERGED (PR #756) |

### rev-w25-fix-pci-config (PR #753)

Hostile re-verification of merge adaf5a7cf (w25-fix-pci-config chain) -- CLEAN 0c/0M/0m/1n. All F-PCI heal sites re-derived; merge fidelity byte-honest.

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-PCFX-REV-1 | n | phys_deny push swallow -- a phys_deny-table-full push drops the denial silently (bounded; table is 16-deep) | platform/device_tree.rs phys_deny path | corr queued on next slot | MERGED (PR #757) |

### rev-w25-fix-untyped-retype (PR #754)

Hostile re-verification of merge 38b56c569 (w25-fix-untyped-retype chain) -- REVISE 0C/0M/0m/2n/2nn. All 7 heals verified correct as designed (scrub-at-carve ordering/extent/coverage, quota parent+pre-watermark, guards/fallback/new()).

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-UR-REV-1 | n | KERNEL_OWNED_MMIO misses kernel-programmed DMAR/HPET/ECAM windows -- slot-20 foreign-untyped scan admits an overlap the fix intended to refuse | cap/space.rs guard set | corr queued | MERGED (PR #761) |
| F-UR-REV-2 | n | frames table unquota'd for Frame/IoMem retype products (12,288 shared slots; F-UR-2 class, disclosed scope cut) | cap registries | corr queued | MERGED (PR #761) |
| F-UR-REV-3 | nn | audit F-UR-1/2 pin anchors stale after heal | r_audit_untyped_retype.rs | healed inline post-#754 | MERGED |
| F-UR-REV-4 | nn | up-to-1-GiB scrub under the single CAP_SPACE lock, bound unaccounted (latency/DoS residual) | untyped retype scrub arm | corr queued | MERGED (PR #761) |

### audit-tlb-liveness (PR pending)

Deep static audit of the TLB liveness bookkeeping state machine -- the
acknowledged-shootdown coordinator (`ShootdownState` machine, REQUEST_*
publication slots, ACKNOWLEDGED_MASK/ACK_FOR_ID epoch accounting, per-CPU
ACTIVE/PENDING vspace records, ONLINE_TLB_CPUS set, `tlb_stale` TCB sweep)
and every consumer of that bookkeeping (IDT vector 251, syscall entry +
fastpath publishes, scheduler install, VMM flush callers + destroy consult,
SMP registration, ECAM shared-half flush). Single-request protocol is sound:
completion cannot be forged, stale/duplicate acks are contained, every defect
is fail-closed. Live defect class: the non-atomic epoch handoff around
REQUEST_STATE. Verdict 0C/0M/1m/7n. Doc: docs/tracku/AUDIT_TLB_LIVENESS_W1.md.
Pin: r_audit_tlb_liveness.

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-TLB-1 | m | post-release `Completed` store can clobber a successor request's Published/IpisSent/WaitingForAcks -- remote handlers early-return on terminal state, successor's target_mask never satisfiable, spurious TimedOut under back-to-back shootdowns (fail-closed, caller rollback) | kernel/src/mm/tlb.rs:541-542,590-591 healed | w25-fix-tlb-liveness | MERGED (PR #763) |
| F-TLB-2 | n | torn (state,id,mask) handler reads across an epoch boundary let a stale in-flight handler inject a bit outside the successor's real target_mask into ACKNOWLEDGED_MASK -- strict equality never holds, spurious TimedOut | kernel/src/mm/tlb.rs healed | w25-fix-tlb-liveness | MERGED (PR #763) |
| F-TLB-3 | n | mid-loop IPI send failure (`?` at :483) aborts with REQUEST_STATE left Published (non-terminal) -- dead request stays handler-acceptable until the next prepare, no terminal transition recorded | kernel/src/mm/tlb.rs healed | w25-fix-tlb-liveness | MERGED (PR #763) |
| F-TLB-4 | n | 8-slot ACTIVE/PENDING registry vs 4-CPU online-mask bound mismatch -- publish_* write cpu<8, registration/shootdown cap cpu<4: slots 4..7 recordable-but-never-targetable, stale PENDING there permanently blocks destroy_vspace | kernel/src/mm/tlb.rs unified MAX_ONLINE_TLB_CPUS | w25-fix-tlb-liveness | MERGED (PR #763) |
| F-TLB-5 | n | ONLINE_TLB_CPUS is set-only (register fetch_or, no clear path) -- a wedged/removed AP poisons every later shootdown permanently; TLB_ACK_SPIN_LIMIT is a fixed loop count not a duration | kernel/src/mm/tlb.rs deadline+quarantine | w25-fix-tlb-liveness | MERGED (PR #763) |
| F-TLB-6 | n | tlb_protocol ShootdownModel diverges from production: model ack accepts only WaitingForAcks (handler accepts Published|IpisSent too), rejects DuplicateAck (handler ORs silently), complete() lacks the state gate, Faulted never produced -- spec mirror, not simulable | kernel/src/mm/tlb_protocol.rs production twin | w25-fix-tlb-liveness | MERGED (PR #763) |
| F-TLB-7 | n | mark_inactive_threads_stale sweeps all MAX_THREADS=256 entries under per-entry locks post-completion while caller's PAGE_TABLE_EDIT_LOCK is still held -- latency amplification on every vspace shootdown | kernel/src/mm/tlb.rs deferred PENDING_STALE_SWEEPS | w25-fix-tlb-liveness | MERGED (PR #763) |
| F-TLB-8 | n | non-topology build indexes the tracker by raw APIC id (current_cpu_index :202-204, send `cpu as u8` :488) -- dense-0..3 assumption; non-dense APIC ids either refuse registration or park records in dead slots (F-TLB-4) | kernel/src/mm/tlb.rs APIC_TO_TLB_INDEX | w25-fix-tlb-liveness | MERGED (PR #763) |

### rev-w25-fix-component-parser (PR #756)

Hostile re-verification of merge f290658c5 (w25-fix-component-parser chain) -- CLEAN 0c/0M/0m/1n/1nn. All F-CP heal sites re-derived on the merged bytes; merge union byte-honest (four kernel/src grant files identical to lane tip; kernel/src delta confined to the declared grant).

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-CPFX-REV-1 | n | TRACK-U `w25-fix-component-parser` row restates "10 tests" but `r_fix_w25_component_parser` carries 11 `#[test]` fns (the lane's own sidecar tail reads "running 11 tests ... 11 passed"); doc drift only | TRACK-U-NATIVE-USERLAND.md :1617 | corr queued | MERGED (PR #759, healed inline by integrator) |
| F-CPFX-REV-2 | nn | `r_audit_component_parser::findings_rows_present` asserts every F-CP row ends `\| OPEN \|` but this merge flipped the rows to `\| MERGED (PR #756) \|` -- audit module 15/16 at merged tip vs the claimed 16/16 (F-UR-REV-3 class; pin-file heal only) | kernel/tests/r01a-host/src/r_audit_component_parser.rs:174 | corr queued | MERGED (PR #759, healed inline by integrator) |
### audit-acpi-firmware

ACPI/firmware-table ingestion audit (21-file deep-walk census 18,157 lines: acpi/{rsdp,sdt,mod,fadt,hpet,mcfg,madt,dmar,ivrs} + consumers main/pci-ecam/mm/pre_if_hpet/hpet_temp_enable/pre_if_pm_timer/intel_vtd/amd_vi/platform-wiring,interrupt,device_tree; enumerated-only adapters + arch platform wiring ~42,700 lines). Verdict 0C/0M/1m/7n. All trust-anchor gates (signature/length/checksum) verified before fields consumed; entry-stride arithmetic bounded; re-parse idempotent. Residual class: firmware-declared phys addresses reach WRITABLE direct-map leaves un-gated on the memory map.

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-ACPI-1 | m | firmware-declared MMIO bases (HPET GAS, MCFG base, DMAR DRHD register_base, IVRS IVHD iommu_base, FADT SystemMemory PM-TMR) reach WRITABLE direct-map leaves with no memory-map/ownership gate -- phys_slice bounds only the table READ; a base over kernel RAM/initrd/framebuffer is a write-what-where via the kernel's own NC|WT|W alias (kernel-side complement of OPEN F-UR-REV-1 slot-20 residual) | acpi/{hpet,mcfg,dmar,ivrs,fadt}.rs field -> mm/mod.rs:318, pci/ecam.rs:328, iommu/intel_vtd.rs:1790, iommu/amd_vi.rs:571, arch/x86_64/pre_if_pm_timer.rs:421 | -- | MERGED (PR #764) |
| F-ACPI-2 | n | XSDT/RSDT entry phys bounded only by direct_map_phys_extent, not region class -- extent >= ~4 GiB puts LAPIC/IOAPIC/HPET/ECAM hole inside the read window (device-register reads while header-hunting); hostile XSDT can also park checksum-valid fake tables in Usable RAM feeding F-ACPI-1 | acpi/mod.rs phys_slice + acpi/sdt.rs enumerate_root | -- | MERGED (PR #764) |
| F-ACPI-3 | n | capacity truncation silently drops denial-carrying records: DMAR structures >32 and IVRS blocks >32 break the walk, so a tail RMRR/IVMD never registers its deny window while its device is still claimed by an earlier include-all unit; MCFG >8/scopes >16/IVHD entries >32 also break (under-claim, fail-closed) | acpi/dmar.rs:148, ivrs.rs:112, mcfg.rs:95, dmar.rs:329,357, ivrs.rs:275 | -- | MERGED (PR #764) |
| F-ACPI-4 | n | find_table first-match: duplicate same-signature entries (dup FACP/HPET/MCFG segment) silently collapse to the first with no dup record | acpi/mod.rs find_table | -- | MERGED (PR #764) |
| F-ACPI-5 | n | x2APIC record accepts reserved APIC id 0xFFFFFFFF verbatim; with Enabled it is a boot candidate and INIT-SIPI targets the reserved id | acpi/madt.rs:281-293 | -- | MERGED (PR #764) |
| F-ACPI-6 | n | IVMD memory_base/memory_length unvalidated (zero-length, wrap, misaligned all parse) while RMRR at least refuses base>limit; consumer registers each IVMD as a deny-list candidate so a bad window authors a wrong DMA fence | acpi/ivrs.rs:195-213 + iommu/amd_vi.rs:122-129 | -- | MERGED (PR #764) |
| F-ACPI-7 | n | reserved/flag bytes checked asymmetrically: DMAR scope reserved refused but DMAR header reserved, IO_APIC reserved byte unchecked; MADT PCAT_COMPAT + DMAR flags carried-unused | acpi/dmar.rs scope vs header, acpi/madt.rs:232 | -- | MERGED (PR #764) |
| F-ACPI-8 | n | FADT accepts pm_tmr_len == 0 with a present PM_TMR_BLK -- inconsistent descriptor frozen verbatim instead of normalized/refused | acpi/fadt.rs:140-149 | -- | MERGED (PR #764) |

### audit-vmexit-dispatch (PR pending)

Deep static audit of the VM-exit dispatch + guest-instruction emulation
layer -- the `VcpuObject::run` entry/inject/exit fold
(`arch/x86_64/vmxrun.rs`), both exit-code decoders and the `VmExit`
taxonomy (`vm.rs`), the in-kernel LAPIC-write emulation
(`vm/guest_apic_runtime.rs`), and the arming consumers
(`vmx.rs` controls/emulators/`vmexit_stub`, `svm.rs` VMCB doors +
IOPM/MSRPM maps). Both decoders are total and the inject machinery
never drops uncounted; the live defect class is the SVM permission
maps born all-zero (unlisted guest port/MSR accesses run on real
hardware). Verdict 1C/0M/4m/3n. Doc:
docs/tracku/AUDIT_VMEXIT_DISPATCH_W1.md. Pin: r_audit_vmexit_dispatch.

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-VXD-1 | m | unconditional instruction exits retire un-emulated -- `exit_advances_rip` advances RIP for VMCALL/GETSEC/INVD/all VMX insns/INVEPT/INVVPID/VMFUNC while the decode maps them to `Unknown{raw}`: the guest's instruction is retired without effect and the leg cannot tell skipped from emulated | kernel/src/arch/x86_64/vmxrun.rs:1258-1260,1508-1561 + vm.rs:3354-3360 | fix lane pending | MERGED (PR #765) |
| F-VXD-2 | C | SVM IOPM/MSRPM born zeroed -- `SvmMaps::new_zeroed_order` fills neither map except inside `#[cfg(guest-apic-bus)]` (iopm 0xff + 6 MSR indexes + x2APIC window): under plain `hypervisor-svm` all 64k I/O ports and every MSR execute on real hardware; under `gab` every unlisted MSR still does (MTRR/PCI-CF8/microcode/SPEC_CTRL/MC banks on guest terms) | kernel/src/arch/x86_64/svm.rs SvmMaps ctor + vm.rs:2068,2126 | fix lane pending | MERGED (PR #765) |
| F-VXD-3 | m | mid-flight `kick_pending` consume precedes the exit decode on both arms while `advance_guest_rip`/`nrip` already retired the instruction -- a CPUID/IO/MSR/CR exit racing a kick reports `VmExit::Kick` and the emulation request is permanently lost | kernel/src/arch/x86_64/vmxrun.rs:1258,1399-1403 + vm.rs:3604-3626 | fix lane pending | MERGED (PR #765) |
| F-VXD-4 | m | I/O decode drops string/REP qualifiers and cannot express `ins*` -- `rep outsb` truncates to one element, `ins*` reports `write=false` whose leg answer lands in RAX not guest [RDI]; wire encode has no string/count fields | kernel/src/vm.rs:3241-3266,3009-3035,564-569 | fix lane pending | MERGED (PR #765) |
| F-VXD-5 | m | `emulate_cr0_write` stores the guest's literal `value` into `VMCS_GUEST_CR0` with no fixed0/fixed1 reconcile or #GP synthesis (the CR4 twin and `sreg_effective` both reconcile; the legality gate exists only for EFER) -- a fixed-1-missing value wedges the vCPU on permanent entry-failure | kernel/src/arch/x86_64/vmx.rs:2611-2631 vs 2639-2649,2684-2690 | fix lane pending | MERGED (PR #765) |
| F-VXD-6 | n | partial-commit shape: `let _ = vmx::advance_guest_rip()` swallows Err, and the `emulate_cr0_write`+PDPT-repair `?` chain propagates after the instruction retired -- guest state advanced on a run that reports failure | kernel/src/arch/x86_64/vmxrun.rs:1258-1259,1279-1337 | fix lane pending | MERGED (PR #765) |
| F-VXD-7 | n | backend parity gaps: SVM arm has no WRMSR legality fold (EFER `#GP` synthesis is VMX-only); `EXIT_NMI`/reason-0 type-2 both decode to `ExternalInterrupt{2}` conflating host-arrived NMIs with guest-deliverable events; SVM injects through a single V_IRQ slot where VMX has the staged/tail queue | kernel/src/vm.rs:3397-3641,3069 + vmxrun.rs:1244-1257 | fix lane pending | MERGED (PR #765) |
| F-VXD-8 | n | LAPIC window split ownership: `observe` consumes `0xfee0_0000..0xfee0_1000` writes kernel-side while reads fall to the VMM, and `map_*` never refuses a gmem overlap of the window -- write/read incoherence a guest can observe | kernel/src/vm/guest_apic_runtime.rs:202-363 + vm.rs map doors | fix lane pending | MERGED (PR #765) |

### rev-w25-corr-untyped-rev (PR #761)

Hostile re-verification of merge 714b7445f (corr-w25-untyped-rev chain, healing F-UR-REV-1/2/4) -- REVISE 0c/0M/2m/1n/2nn. All three healed shapes verified correct as designed within their disclosed scopes (registration ordering + dedup + guard consult; ParentRef identity + quota-before-watermark; 2 MiB chunk bound under the disclosed single-lock hold); merge union byte-honest on kernel/src (space.rs identical to lane tip, main.rs clean 3-way union). Findings: one silent test-module decl loss carried through the merge, one AMD arm the registration never covers (already inside OPEN F-ACPI-1's scope), one audit module the heal itself drifted while the integrator re-aimed its siblings, one carried abi-freeze marker cite-shape FAIL, and one ledger clobber a POST-REVIEW upstream merge committed reverting this section's own MERGED flips.

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-CUR-REV-1 | m | `pub mod r_urt_rev1;` silently dropped at merge f290658c5 where both parents carried it -- r_urt_rev1.rs (834 lines, 11 `#[test]` fns) dead on disk while MODS admit + census `"r_urt_rev1.rs" => 91` + the decl-block comment still claim it; r_audit_merge21/22/23 decl pins RED at merged tip; re-aimed decls cell 1_388 bakes the loss | kernel/tests/r01a-host/src/lib.rs | corr queued | MERGED (PR #766, healed inline by integrator) |
| F-CUR-REV-2 | nn | `register_kernel_mmio_from_acpi` never reads `tables.ivrs` -- AMD-Vi IVHD `iommu_base` programmed via `AmdRegs::map` (amd_vi.rs:186 under `iommu-program`) admits through the slot-20 scan on AMD hosts; disclosed scope is DMAR/HPET/ECAM and the class is already OPEN as F-ACPI-1 | kernel/src/cap/space.rs:237-276 | inside F-ACPI-1 scope | MERGED (PR #769) |
| F-CUR-REV-3 | n | `r_audit_untyped_retype.rs` red at merged tip -- drift authored by this lane's own heal (`defect_state_pins` anchors the dead single-shot `write_bytes(frame_ptr, 0, total_size as usize)`; `lexical_recount_matches_doc` 15/25 cells drifted) while declared "frozen, byte-untouched" in the corr sidecar and the integrator re-aimed its siblings; F-UR-REV-3-class | kernel/tests/r01a-host/src/r_audit_untyped_retype.rs:266 + lexical cells | corr queued | MERGED (PR #766, healed inline by integrator) |
| F-CUR-REV-4 | nn | abi-freeze checker prints embedded `FAIL (regen provenance @ 240cc1078e09): amendment marker(s) cite evidence that does not resolve` -- `| wording |` cite shape at ABI-FREEZE-1.0.md:604-605 + manifest:1737-1738 predates the merge (Oct 1 ambient); final gate verdict still PASS | tools/check-abi-freeze.sh + conformance/abi-freeze-1.0.manifest.txt | -- | MERGED (PR #769) |
| F-CUR-REV-5 | m | upstream merge 88370ea46 (PR #762, w25-audit-vmexit-dispatch) reverted the disclosed F-UR-REV-1/2/4 `MERGED (PR #761)` flips in this file back to the pre-#761 `corr queued \| OPEN` rows verbatim (stale-side union resolve on a lane branched before #761); still reverted at tip 3e5ba6917 -- the flips are verified correct at the merge under review | docs/tracku/AUDIT_FINDINGS.md:368-371 | corr queued | MERGED (PR #766, flips restored by integrator) |
| F-FTLB-REV-1 | n | quarantine advisory: `register_online_cpu_index` (kernel/src/mm/tlb.rs:274, `ONLINE_TLB_CPUS.fetch_or`) never consults `QUARANTINED_TLB_CPUS` (zero readers) -- a duplicate/retry `publish_tlb` re-add resurrecting a wedged CPU into target masks | kernel/src/mm/tlb.rs:274 + smp.rs:2289-2291 | corr queued | MERGED (PR #771) |
| F-FTLB-REV-2 | n | handler re-verify tests phase equality not request identity: `REQUEST_STATE != state` (kernel/src/mm/tlb.rs:765) false-bails on the request's own Published->IpisSent / IpisSent->WaitingForAcks advance -- dropped ack -> spurious TimedOut quarantining a healthy CPU; spec mirror diverges exactly here | kernel/src/mm/tlb.rs:765 vs :813 | corr queued | MERGED (PR #771) |
| F-FTLB-REV-3 | n | F-TLB-4 ledger row carried a stray `|` cell split (destroy_vspace site cell) -- records drift emitted by the merge's ledger flip | docs/tracku/AUDIT_FINDINGS.md | -- | MERGED (healed in union window -- row clean at this merge) |
| F-ACFIX-REV-1 | M | Intel `map_domain_page` leaf door never gated: amd_vi.rs:338 refuses device-mmio leaf but intel_vtd.rs:801-819 writes slpt_leaf with zero memory-map consult -- QEMU's intel_iommu path inherits the gap | kernel/src/iommu/intel_vtd.rs:801-819 | corr queued | MERGED (PR #773) |
| F-ACFIX-REV-2 | M | SDT class gate covers only 36-byte header: root table phys (rsdp.xsdt_address/rsdt_address ungated at sdt.rs:110) and declared-length body (read_descriptor phys_slice to 1 MiB at sdt.rs:88) ride outside the classifier | kernel/src/acpi/sdt.rs:88,110 + rsdp.rs:44-45 | corr queued | MERGED (PR #773) |
| F-ACFIX-REV-3 | m | `Reserved` class nondisjoint: admits device reads for acpi_data AND reserved-RAM writes for device_mmio | kernel/src/mm/mod.rs classifier | corr queued | MERGED (PR #773) |
| F-ACFIX-REV-4 | m | duplicate signature first-copy-wins on firmware-controlled order: shadow DMAR/IVRS placed first wins; warn-only for denial-carrying signatures | kernel/src/acpi/mod.rs:195-214 | corr queued | MERGED (PR #773) |
| F-ACFIX-REV-5 | m | reserved-byte sweep asymmetric inside MADT: LAPIC_ADDRESS_OVERRIDE u16 entry[2..4], LOCAL_X2APIC u16 entry[2..4], X2APIC_NMI entry[9..12] unchecked while neighboring fields refuse | kernel/src/acpi/madt.rs:287-325 | corr queued | MERGED (PR #773) |
| F-ACFIX-REV-6 | n | sibling sentinel unchecked: TYPE_LOCAL_APIC accepts apic_id 0xFF (per-spec unusable xAPIC id) while X2APIC refuses u32::MAX | kernel/src/acpi/madt.rs:233 | corr queued | MERGED (PR #773) |
| F-ACFIX-REV-7 | n | recorded policy drifts from code: outer structures/blocks list refuses before record classification (not warn+under-claim); dd_enable sidecar claim wrong | docs + sidecar claims | corr queued | MERGED (PR #773) |

### w25-audit-sched-smp-timer

Record-only deep static audit of the scheduler + SMP + timer/interrupt-driven preemption surface (runqueue invariants, remote mailbox/migration staging, timeslice accounting, idle/halt, IPI vectors, GS cpu-local) at `wave1/integration` tip `2d46a7cf6` (14-file deep-walk, 16,472 lines). Verdict 0c/1M/2m/3n. Doc: `docs/tracku/AUDIT_SCHED_SMP_TIMER.md`. Pin: `r_audit_sched_smp_timer`.

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|

### w25-audit-irq-ipi

Record-only deep static audit of the interrupt subsystem end to end (LAPIC/xAPIC IPI senders + delivery semantics, TLB shootdown broadcast beyond the liveness audit's boundary, IOAPIC redirection, LAPIC one-shot timer, IRQ capability registry + syscall doors, IDT dispatch arms, NMI/#MC/#DF surface, syscall-path disable/enable discipline) at `wave1/integration` tip `0b13f4bd9` (15-file deep-walk, 24,928 lines). Verdict 0c/3M/4m/3n. Doc: `docs/tracku/AUDIT_IRQ_IPI.md`. Pin: `r_audit_irq_ipi`.

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-IRQ-1 | M | `BOUND_INTERRUPTS` taken blocking in hardirq (`trigger_hardware_interrupt`) while the dead-notification evict sweep inside `drain_pending_irq_deliveries` and `unbind_irq_lines_for_claim` hold the same lock at IF=1 (reclaim `sti` thread, ap_idle_loop, BSP loop) -- an IRQ landing mid-hold spins on a mutex the preempted context can never release: same-CPU wedge that cascades into TLB-timeout quarantine; the codebase fixed this exact class for ORPHANED_MSI_ROUTES but never for the registry | kernel/src/syscall/mod.rs:9301 + abi.rs:1361,1430 + cap/space.rs:1812,12893 + sched/scheduler.rs:5099 + main.rs:1981 | fix-w25-irq-ipi | MERGED (PR #778) |
| F-IRQ-2 | M | IPI send path not IRQ-atomic: `send_ipi_to_logical` clones `R02BI1_FROZEN_TOPOLOGY` (spin::Mutex) and writes ICR_HI then ICR_LO unguarded -- an IF=1 send (drain-side unblock -> send_preemption_ipi) preempted by vec252's own send deadlocks in the ISR on the topology mutex or tears the pair so the outer ICR_LO commits against the ISR's ICR_HI (IPI misdirected/lost; TLB arm converts to quarantine) | kernel/src/arch/x86_64/smp.rs:394,410,2477-2493 + sched/scheduler.rs:1126,3454,5099 + twins smp.rs:2407-2474 | fix-w25-irq-ipi | MERGED (PR #778) |
| F-IRQ-3 | M | TLB ack timeout permanently quarantines a transiently-slow live CPU: deadline break -> `mark_tlb_cpu_offline` clears ONLINE_TLB_CPUS one-way (no re-onboard path) -- the evicted CPU keeps executing its recorded vspace with stale TLBs while every later shootdown excludes it: fail-closed degrades to fail-open for exactly the CPU evicted | kernel/src/mm/tlb.rs:95,379-390,505-522,684-712 | fix-w25-irq-ipi | MERGED (PR #778) |
| F-IRQ-4 | m | IRQ line 0 bindable (bind door checks `irq >= MAX_IRQ_LINE` but never `irq == 0`) -> RTE 0 delivers vector 32 = the LAPIC-timer arm: phantom ticks + a starved bound notification; vector-namespace collision is silent | kernel/src/syscall/mod.rs:4689 + arch/x86_64/idt.rs:189 | fix-w25-irq-ipi | MERGED (PR #778) |
| F-IRQ-5 | m | delivery vectors 168-249 and 255 have not-present IDT gates while the LAPIC's own spurious vector is programmed 255 -- a stray/spurious delivery vectors through P=0 -> #GP -> halt_loop: silent CPU loss on a vector the kernel itself wired | kernel/src/arch/x86_64/idt.rs (init stub ranges) + smp.rs:1985,2219 | fix-w25-irq-ipi | MERGED (PR #778) |
| F-IRQ-6 | m | mask-on-arrival drops edges on edge-triggered bindings (ISR masks RTE before queueing; only SYS_IRQ_ACK unmasks -- edge RTEs don't latch while masked); boot-armed unbound lines 1/4 self-disarm on first edge; singleton-per-line dedupe leaves INTx sharers unbindable while one bound sharer's ack-pending masks all | arch/x86_64/idt.rs:197 + syscall/mod.rs:264-266 arm + ~4767 dedupe + ~6390 unmask | fix-w25-irq-ipi | MERGED (PR #778) |
| F-IRQ-7 | m | locked `serial_println!` inside interrupt-gate exception handlers ([#GP DEBUG]/[#PF DEBUG] before the recovery leg): a synchronous fault raised inside a SERIAL hold re-locks the same mutex in exception context -- spins forever on the faulting stack; emergency_write exists for exactly this class | kernel/src/arch/x86_64/interrupts.rs:482,557 + serial.rs:35 | fix-w25-irq-ipi | MERGED (PR #778) |
| F-IRQ-8 | n | non-topology TLB IPI sender writes bare `TLB_IPI_VECTOR` (0xFB) to ICR_LO -- no `0x0000_4000` Level-Assert bit unlike every sibling sender (0x4000|vector): a LAPIC enforcing the Level field drops every shootdown IPI -> mass ack timeouts (feature-off build arm) | kernel/src/mm/tlb.rs:441-449 vs smp.rs:2411,2445,2467,2490 | fix-w25-irq-ipi | MERGED (PR #778) |
| F-IRQ-9 | n | LAPIC one-shot reprogram order: `set_oneshot` stores the NEW `last_oneshot_us` before the arm, and inside the arm the LVT is unmasked ~9 lines before the new initial count -- a stale in-flight count firing early is charged at the new interval (scheduler-clock overcharge) | kernel/src/arch/x86_64/mod.rs:128 + smp.rs:790-799 + sched/scheduler.rs:2341 | fix-w25-irq-ipi | MERGED (PR #778) |
| F-IRQ-10 | n | `configure_irq_shaped` writes RTE hi then lo unmasked (torn-RTE misdelivery window per reprogram); `ArchLayer::send_ipi` stub is a silent no-op ("Phase 3") -- trait-routed IPIs drop with no diagnostic | kernel/src/arch/x86_64/ioapic.rs:165-166 + mod.rs:164 | fix-w25-irq-ipi | MERGED (PR #778) |










### w25-audit-fault-entry
Record-only deep static audit of the exception/fault/interrupt entry-exit machinery + syscall entry boundary (arch/x86_64/**: interrupts, syscall entry stubs, idt/gdt/tss, #PF/#GP/#DF/NMI/MCE/#UD handlers, cs&3 ring gate, fault_snapshot + fault_handler cap chain, park_faulted, usercopy recovery window, syscall entry sanitization, IST stacks, nested-fault policy, resumption correctness) at `wave1/integration` tip `ed65093ae` (16-file census, 30,495 lines). Verdict 0c/2M/3m/5n. Doc: `docs/tracku/AUDIT_FAULT_ENTRY.md`. Pin: `r_audit_fault_entry`.
| F-FE-1 | M | fault forward is lossy when no receiver is parked: `ep.send` queues the faulted thread as a sender (BlockedOnSend + ipc_message stamp + send node), then the `Blocked` arm calls `remove_thread_from_ipc_queues` + parks Faulted -- the fault notification is withdrawn; a recv-loop handler misses every fault raised outside its parked-in-recv window and the thread stays Faulted until an out-of-band SYS_TCB_FAULT_REPLY | kernel/src/arch/x86_64/interrupts.rs:801-810,862-874 + kernel/src/ipc/endpoint.rs:1273-1291 | fix-w25-fault-entry | fix-w25-fault-entry | MERGED (PR #780) |
| F-FE-2 | m | node-steal race between send-queue insert and withdraw: `with_endpoint_mut` drops the cap hold before `remove_thread_from_ipc_queues` re-takes it; a remote `receive` pops the fresh send node, delivers the fault once, flips the faulted thread Ready + pending_ipc, `block_current(Faulted)` refuses (Ready not parkable) -> iretq resumes the faulting RIP -> duplicate fault forward + a phantom pending_ipc consumed by the next IPC door | kernel/src/arch/x86_64/interrupts.rs:801-810,862-874 + kernel/src/sched/scheduler.rs:2688-2712 | fix-w25-fault-entry | fix-w25-fault-entry | MERGED (PR #780) |
| F-FE-3 | M | SMEP|SMAP never enabled in host CR4: `context::init_fpu` sets only OSFXSR|OSXMMEXCPT(+OSXSAVE); every user page is ring0-readable/writable (boundary exists only in the software U/S walk -- stray kernel derefs of user VA are silent) and ring0-executable (a corrupted kernel RIP into a user page runs attacker content) | kernel/src/arch/x86_64/context.rs:340-360 | fix-w25-fault-entry | fix-w25-fault-entry | MERGED (PR #780) |
| F-FE-4 | m | fastpath commit/consume crosses a lock boundary: `try_fastpath_lookup` writes CPU_LOCAL target_* + flips the receiver Ready under THREADS+CAP_SPACE, releases every lock, then the asm leg does `mov cr3` + `mov rsp, gs:[88]` + frame loads -- a remote TCB destroy winning the inter-leg race leaves `target_kframe` naming a reclaimable kernel stack and the resumed frame reads stale VA | kernel/src/arch/x86_64/syscall.rs:174-186,217-252,469,731-747,1020-1041,1277-1299 | fix-w25-fault-entry | fix-w25-fault-entry | MERGED (PR #780) |
| F-FE-5 | m | diagnostics precede the usercopy redirect in both fault handlers: #PF runs `r01e_note_page_fault` + locked `#PF DEBUG` serial print before `usercopy_redirect_target`; #GP runs locked `#GP DEBUG` before the redirect -- safe today (only pre-redirect lock is SERIAL, r01e try_locks, dump is F-ARCH-A2 bounded) but the F-ARCH-A3 recovery-first discipline ends before handler entry | kernel/src/arch/x86_64/interrupts.rs:482-503,533-581 | fix-w25-fault-entry | fix-w25-fault-entry | MERGED (PR #780) |
| F-FE-6 | n | `unhandled_interrupt` fail-open: catch-all prints and RETURNS for reserved vectors 21-31 and uncovered 168-249/255 -- a real exception-vector delivery livelocks; the IDT wires stubs for 0-167 regardless so enabling a future architected vector turns the catch-all into the loop | kernel/src/arch/x86_64/idt.rs:255-283 + kernel/src/arch/x86_64/interrupts.rs:699 | fix-w25-fault-entry | fix-w25-fault-entry | MERGED (PR #780) |
| F-FE-7 | n | post-swapgs->pre-sysretq NMI/#MC/#DF window runs with GS.base=user under a kernel-cs frame (stub `swapgs` gated on cs&3 skips it): benign today (port-only emergency writes + LAPIC cpu index) but the F-22-12 invariant is documented only on the syscall-exit legs, not the IDT stub side, and unenforced | kernel/src/arch/x86_64/idt.rs:95-156 + kernel/src/arch/x86_64/syscall.rs:204-213 | fix-w25-fault-entry | fix-w25-fault-entry | MERGED (PR #780) |
| F-FE-8 | n | `tcb.syscall_frame` is never cleared on syscall exit -- the field holds a dead-frame pointer between syscalls; sound today because every consumer also gates on `state == BlockedOnReceive` + in-hold re-verify, but the live-frame contract is implicit | kernel/src/syscall/mod.rs:~50,397-407,438,5162,5698-5713 + kernel/src/arch/x86_64/syscall.rs:668,872,955,1299 | fix-w25-fault-entry | fix-w25-fault-entry | MERGED (PR #780) |
| F-FE-9 | n | stale armed usercopy triple outlives its copy on a vacated CPU: disarm/recover clears only the CURRENT cpu's slots while `usercopy_redirect_target` scans all 4 (F-ARCH-1-6); benign today since the armed range is code-universal and every slot's recover_rip converges, but the redirect window outlives the owning copy | kernel/src/mm/usercopy.rs + kernel/src/arch/x86_64/interrupts.rs:354-412 | fix-w25-fault-entry | fix-w25-fault-entry | MERGED (PR #780) |
| F-FE-10 | n | dead legacy KERNEL_GS_BASE save pair in vmx.rs: `save_kernel_gs_base_for_launch` never called; `restore_kernel_gs_base_after_launch` `swap(0)`s a static that is always 0 -> no-op; the real handoff is the W15_SWAP_MSRS per-VMCS load/store area -- the comment claims a save path that does not run | kernel/src/arch/x86_64/vmx.rs:36-48,68-78,1772-1799 | fix-w25-fault-entry | fix-w25-fault-entry | MERGED (PR #780) |

### rev-w25-fix-irq-ipi
Hostile re-verification of merged fix-w25-irq-ipi (PR #778). Verdict REVISE 0c/0M/1m/2n; all 10 heals verify TRUE at merged tip.
| F-IIRQ-REV-1 | m | F-IRQ-7 emergency-write conversion partial: ~40 locked `serial_println!` sites survive inside 13 exception handlers + `park_faulted`/`unhandled_interrupt`/`usercopy_recovery_self_test` -- same lock-inversion class under #NMI | kernel/src/arch/x86_64/interrupts.rs (handler bodies) | corr-w25-fix-irq-ipi-rev | MERGED (PR #784) |
| F-IIRQ-REV-2 | n | `send_tlb_shootdown_ipi_apic` unbounded ICR-idle spin inside `without_interrupts` (F-IRQ-2 class on the non-topology sender) | kernel/src/mm/tlb.rs:515 | corr-w25-fix-irq-ipi-rev | MERGED (PR #784) |
| F-IIRQ-REV-3 | n | `IRQ_LINE_LEVEL` store precedes the masked reprogram hold -- live re-shapes consult new shape while HW delivers old | kernel/src/arch/x86_64/ioapic.rs:182 | corr-w25-fix-irq-ipi-rev | MERGED (PR #784) |











| F-SCHED-4 | M | scheduler locks taken blocking inside IRQ/IPI handlers (vec250 yield_now `CORE_QUEUES[cpu].lock()`; vec252 handle_pull_task_ipi; timer IRQ blocking `THREADS` holds at pick/do_switch/drain_expired/timeout-purge) while sibling acquisitions run unguarded with IF=1 reachable (unblock_thread_inner_pred:3397-3468 + drain_pending_irq_deliveries via idle-loop/reclaim `sti` windows) -- a timer IRQ expiring an armed waiter mid-drain, or an inbound IPI landing inside an IF=1 queue hold, spins on a lock the preempted context can never release: single-core livelock-deadlock that propagates to remote wakers | kernel/src/sched/scheduler.rs:2657,5999-6077,2026,2197,2565,3397-3468 + idt.rs vectors + abi.rs:1281-1347 + interrupts.rs:220 | fix-w25-sched-smp | MERGED (PR #775) |
| F-SCHED-5 | m | #NM lazy-FPU handler takes blocking `CORE_QUEUES[cpu_id].lock()` + `with_tcb_mut` THREADS holds in exception context -- exceptions ignore IF, so an FPU/SSE instruction inside any lock-hold (compiler-emitted or drifted) routes to a handler that spins on the held lock: self-deadlock; in-tree comments acknowledge the class but defend only by keeping FPU ops out of holds | kernel/src/arch/x86_64/interrupts.rs:219-260 + scheduler.rs:5226-5230 | fix-w25-sched-smp | MERGED (PR #775) |
| F-SCHED-6 | m | preemption IPI sent while the sender still holds the target CPU's `CORE_QUEUES` lock (unblock_thread_inner_pred guard 3406->3468, send at 3450-3459; same shape via set_affinity 3923/4021) and `send_ipi_to_logical`'s ICR delivery-status spin is unbounded inside that hold -- a wedged LAPIC turns the send into a queue-global deadlock; bounded-spin latency otherwise | kernel/src/sched/scheduler.rs:3406-3468 + kernel/src/arch/x86_64/smp.rs:2485-2488 | fix-w25-sched-smp | MERGED (PR #775) |
| F-SCHED-7 | n | tick charge reads the *programmed* interval (`last_oneshot_us` shadow) not measured elapsed -- IRQ delivery latency is silently dropped from `local_ticks`/published `sched_now_us` (deadlines fire late in wall terms), and the post-lock tail (timeout purge + migration sweep + switch) is charged to the next tick's `q.current` | kernel/src/sched/scheduler.rs:2341-2350,2368-2480 + arch/x86_64/mod.rs:130 | fix-w25-sched-smp | MERGED (PR #775) |
| F-SCHED-8 | n | vec252 handler runs the full 256-queue steal scan + FPU save + mailbox + nested locks in hardirq (IRQ-off amplification on the busiest CPU), and `PULL_REQUESTS` enqueue overflow is silently dropped (`let _`) -- an uncounted lost-pull channel | kernel/src/sched/scheduler.rs:5985-6082,5158 | fix-w25-sched-smp | MERGED (PR #775) |
| F-SCHED-9 | n | `execute_switch`'s `cpu >= 4` early-return sits after the pending switch is committed (`q.current` repointed) and after TSS/kernel-rsp writes -- if reachable it returns without `switch_to`/FPU flush, a committed current lie; dead code today because callers OOB-panic first | kernel/src/sched/scheduler.rs:5873-5894 | fix-w25-sched-smp | MERGED (PR #775) |

### w25-audit-loader-spawn

Record-only deep static audit of the loader/spawn path (ELF bytes + spawn arguments -> running task): `kernel/src/loader*/**` plus the spawn/init doors in `kernel/src/syscall/**` (TCB_CREATE/BIND/CONFIGURE/START, VSPACE_CREATE/MAP_FRAME, PROCESS_EXIT, mint/copy/move doors), the bootstrap component's privilege grant, manifest -> initial-capability mapping, entry/stack setup, and half-spawned-task cleanup at `wave1/integration` tip `847168717`. 11-file deep-walk spine (5,741 lines) + door-arm/partial reads over syscall/mod, cap/space, sched/{scheduler,tcb}, mm/vmm, main. Verdict 0c/1M/1m/5n. Doc: `docs/tracku/AUDIT_LOADER_SPAWN.md`. Pin: `r_audit_loader_spawn`. Survives the landed F-CP-1..7 / F-UR / F-LD-1..5 / ELF-audit heals.

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|







### w25-audit-vspace-memory
Record-only deep static audit of memory management + virtual address spaces (kernel/src/mm/**: usercopy, user_range, vmm, frame, pmm, tlb{,_protocol,_targets}, address, mod; VSpace create/destroy/reclaim lifecycle, frame retention/refcount, page-table walk/edit, TLB shootdown policy, user-pointer validation boundary, direct-map invariants, revoke/teardown on VSpace death) at `wave1/integration` tip `ba94bf018ecf9f43d7557c01e905a7ebc76587f0`. Verdict 0c/1M/4m/5n. Doc: `docs/tracku/AUDIT_VSPACE_MEMORY.md`. Pin: `r_audit_vspace_memory`.
| F-VS-1 | M | kernel-half divergence: `create_new_vspace` snapshots PML4[256..512] once from `active_pml4()` (the caller's root), while post-boot kernel-half installs (`map_mmio_region`, `map_ecam_page`, MMIO flag helpers) write only the boot kernel PML4 -- an install into a previously-absent PML4 slot (phys beyond populated direct-map slots, fresh kernel VA) never reaches any existing user VSpace and #PFs under its CR3; no propagation mechanism exists | kernel/src/mm/vmm.rs:1881 + vmm.rs:198 + kernel/src/pci/ecam.rs:328 | fix-w25-vspace-memory | MERGED (PR #782) |
| F-VS-2 | m | `unmap_page`'s `ShootdownFailed` arm clears the PTE then returns Err WITHOUT the phys -- the caller cannot name the frame whose remote translation is unproven; the three door paths mark+retry (mark_mapping_pending / retry_vspace_shootdown) but the `let _ = vmm.unmap_page(...)` teardown sites (space.rs x5, syscall/mod.rs x2) discard both outcomes silently -- no pending mark, no re-drive | kernel/src/mm/vmm.rs:1299-1316 + kernel/src/cap/space.rs:8817,8905,8984,9020,9103 + kernel/src/syscall/mod.rs:1993,4490 | fix-w25-vspace-memory | MERGED (PR #782) |
| F-VS-3 | m | `reclaim_unregistered_vspace` refuses only `VSpaceRegistration::Registered` -- a `Destroyed` root (tables already freed, phys reissued) is walked anyway; present-looking garbage entries produce `leaf_phys`/`table_phys` that pass `cap_owns_phys`/`pmm.free` on frames now owned by a new incarnation -> live frame freed under another owner -> PMM double-issue | kernel/src/mm/vmm.rs:2872-2920 | fix-w25-vspace-memory | MERGED (PR #782) |
| F-VS-4 | m | PMM `free(addr, order)` validates range+allocated+alignment-to-order but never the block's recorded order/base: `free(interior_page, 0)` inside a live larger allocation passes every check, coalesces, and pushes the interior page onto the free list while still owned -> next allocate(0) double-issues it | kernel/src/mm/pmm.rs:975-1045 | fix-w25-vspace-memory | MERGED (PR #782) |
| F-VS-5 | m | armed usercopy window (gs:[16] recover_rip + gs:[96]/[104] bounds) is unconditional per-CPU state with no save/restore or depth guard -- a second copy on the same CPU (preemptible syscall path or IRQ-context caller) overwrites then clears the arm; the outer copy's rep movsb then runs unarmed and a user-page fault escapes the redirect -> ring0 #PF in copy context (latent: held safe only by an undocumented IF=0 contract on every caller) | kernel/src/mm/usercopy.rs:66-104 | fix-w25-vspace-memory | MERGED (PR #782) |
| F-VS-6 | n | `remove_free` (and `print_stats`) walk the intrusive free lists with no hop bound while the diagnostic walks (`free_list_contains`, `verify_reservations`) are bounded -- a stray write that makes a list cyclic wedges `free()` under PMM.lock() forever -> global allocator deadlock with no diagnostic | kernel/src/mm/pmm.rs:698-730 | fix-w25-vspace-memory | MERGED (PR #782) |
| F-VS-7 | n | unmap paths clear only the leaf PTE -- intermediate PT/PD/PDPT frames are never reclaimed until VSpace destroy; ring3 FRAME_MAP/UNMAP churn across distinct VA regions grows a live VSpace's kernel table footprint monotonically (~4KiB per 2MiB window), uncharged by per-frame record caps | kernel/src/mm/vmm.rs:1248-1298 + 2445 | fix-w25-vspace-memory | MERGED (PR #782) |
| F-VS-8 | n | `arm_stale_sweep` stores the ring slot BEFORE `PENDING_STALE_COUNT.fetch_add` -- a dispatch-path `stale_sweep_pending_for` consult in the gap reads COUNT==0 and misses the armed mark; and the `fetch_add % 8` cursor wrap can overwrite a still-armed slot, silently dropping its sweep (adjacent to F-TLB-7, which did not name the ordering/wrap) | kernel/src/mm/tlb.rs:414-455 | fix-w25-vspace-memory | MERGED (PR #782) |
| F-VS-9 | n | `validate_user_window` emits a locked `serial_println!` per unmapped/insufficient page -- a ring3 syscall with a large bad window runs ~262K locked prints per call, serializing every CPU's diagnostics on the same lock | kernel/src/mm/usercopy.rs:325-340 | fix-w25-vspace-memory | MERGED (PR #782) |
| F-VS-10 | n | F-20-10 allocated-frame detector designed-off above a 4GiB managed span: `finalize_detector` needs `order` sized to `pages` and disables the bitmap at `order >= MAX_ORDER` -- any machine with a managed phys span >4GiB runs `detector_disabled` frees (O(list) free_list_contains + parked_frees) for its whole lifetime | kernel/src/mm/pmm.rs:824-848 | fix-w25-vspace-memory | MERGED (PR #782) |
| F-VSM-REV-1 | m | F-VS-5 heal incomplete: `prior_arm` snapshots gs:[16]/[96]/[104] but not gs:[136] (the F-FE-9 `usercopy_arm_epoch` cell) -- a nested copy stamps its own epoch into [136], restores the outer triple, then its own exit `disarm_stale_slots(E_self)` CAS-matches the still-E_self slot and clears the just-restored arm; deterministic on every same-CPU nested copy, the outer rep movsb resumes unarmed (F-VS-5 mechanism through the epoch channel) | kernel/src/mm/usercopy.rs copy_from_user :113-122/:197-208 + copy_to_user :262-277/:331-342 + disarm_stale_slots :26-41 | corr-w25-fix-vspace-memory-rev | MERGED (PR #790) |
| F-VSM-REV-2 | n | F-VS-2's retry/mark contract covers only the seven named sites: initramfs rollback `let _ = vspace.unmap_page(...)` still drops frame name + error silently; delete_thread's stack-unmap Err arm and release_provisioned_user_stack's Err arm log-and-leak with no re-drive/pending mark; MAP_ANON rollback Err(_) prints and rolls on -- frames leak-not-free (correct direction) but the owed invalidation is never re-proven | kernel/src/loader/mod.rs:382 + kernel/src/sched/scheduler.rs:5396-5402 + kernel/src/syscall/helpers.rs:309-314 + kernel/src/syscall/mod.rs:6868-6872 | corr-w25-fix-vspace-memory-rev | MERGED (PR #790) |
| F-VSM-REV-3 | m | F-VS-7's upward reclaim frees emptied PT/PD/PDPT frames via `pmm.lock().free` inside `unmap_page_no_flush` -- BEFORE `unmap_page`'s acknowledged `flush_vspace_invalidations_batched`, and stays freed on ShootdownFailed; a remote CPU holding a cached non-leaf structure entry for the reclaimed level walks the freed/reissued frame and can install translations out of it (same class as F-VS-2: a frame returned while remote consultation is unproven) | kernel/src/mm/vmm.rs:1300-1390 (unmap_page_no_flush reclaim) + :1410-1425 (flush ordering) | corr-w25-fix-vspace-memory-rev | MERGED (PR #790) |
| F-LS-1 | M | `SYS_TCB_CONFIGURE` cspace-root override (r8) gates on `CapRights::READ` -- no GRANT check, no owner check -- so a READ-right CNode cap minted for inspection authorizes binding a new thread INTO that foreign root; the child then exercises every cap in it at full rights, bypassing `resolve_source_grantable`'s GRANT gate that CNODE_COPY/MINT enforce (delegation_binding_gate skipped too) | kernel/src/syscall/mod.rs:3278 + sched/scheduler.rs:4176+ (configure_user_thread set_cspace) + cap/space.rs:3649+ (GRANT gate bypassed) | fix-w25-loader-spawn | fix-w25-loader-spawn | MERGED (PR #779) |
| F-LS-2 | m | declared spawn policy dead-on-arrival: `spawn_component` consumes only identity+abi; `spec.grants`/`spec.runtime`/`spec.isolation` (validated by `validate_declared_grants` + quota gates) are never installed -- the component instead gets `create_minimal_root_cspace` = self CNode ALL + 4 MiB bootstrap Untyped ALL regardless of declarations: authority wider AND narrower than declared (undeclared retype power, declared grants inert, memory/cpu/storage limits unenforced) | kernel/src/component/consumer.rs:653-657,676 + kernel/src/cap/space.rs:14728,:2924-2953,:159 + component/validator.rs unwired quota legs | fix-w25-loader-spawn | fix-w25-loader-spawn | MERGED (PR #779) |
| F-LS-3 | n | `spawn_user_process` discards `register_vspace_record`'s return -- a full registry/tombstone leaves init's own vspace NeverRegistered so every stored-root door silently refuses init's own maps (no log, no unwind); the component twin checks + unwinds on the same call | kernel/src/loader/mod.rs:287 vs kernel/src/component/consumer.rs:696-708 | fix-w25-loader-spawn | fix-w25-loader-spawn | MERGED (PR #779) |
| F-LS-4 | n | init spawn's post-load legs `.expect`-panic on mid-spawn exhaustion (PMM stack alloc/map, telemetry map, inventory publish, create_root_cspace, create_user_thread) leaving a half-armed vspace -- diverges from F-LD-5's honest-error convention and the consumer's transaction-complete unwind_spawn | kernel/src/loader/mod.rs:56-73,158-164,275-277,309-320 + kernel/src/loader/inventory.rs:22-25 | fix-w25-loader-spawn | fix-w25-loader-spawn | MERGED (PR #779) |
| F-LS-5 | n | component-table registration is ephemeral: `consume_collection_and_spawn` returns BootSet{name,thread_idx,cspace_root,vspace_root,gen}; main.rs logs the count and drops it -- no persistent kernel-side component registry anchors later lifecycle ops (destroy/update-by-name, component/lifecycle revision paths) | kernel/src/component/consumer.rs (BootSet shape) + kernel/src/main.rs:1898-1900 | fix-w25-loader-spawn | fix-w25-loader-spawn | MERGED (PR #779) |
| F-LS-6 | n | `SYS_TCB_SET_IPC_BUFFER` (and the bind-notification twin) resolves the frame CPtr inside the TARGET's root -- a holder of only TCB-WRITE on the victim installs the IPC-write binding on ANY READ|WRITE Frame cap the victim owns (incl. victim frames mapped RO); kernel IPC delivery writes payload into that phys via direct map, bypassing the victim's PTE permissions -- frame-level write not named by the TCB-WRITE contract, provenance unrecorded | kernel/src/syscall/mod.rs:2887,:2949 + kernel/src/cap/space.rs:13715-13743 | fix-w25-loader-spawn | fix-w25-loader-spawn | MERGED (PR #779) |
| F-LS-7 | n | `SYS_TCB_CREATE` clones the caller's cspace root + vspace root into the child wholesale and the door set never forces fresh roots -- a child configured with entry/stack but no overrides STARTs inside the parent's complete authority set (spawn default = maximal sharing; no door warns or requires the restrict step) | kernel/src/syscall/mod.rs:2304+ (create door) + kernel/src/sched/scheduler.rs:1867+ (create_managed_user_thread root clones) | fix-w25-loader-spawn | fix-w25-loader-spawn | MERGED (PR #779) |


### w25-audit-vmx-worldswitch
Record-only deep static audit of the VMX/SVM guest world-switch boundary (guest<->host transition): `kernel/src/vm.rs` + `kernel/src/vm/**` + `kernel/src/arch/x86_64/{vmx,vmxrun,svm}.rs`, the `SYS_VCPU_RUN`/`SYS_VM_VCPU_INIT`/`SYS_VM_RESET` door arms, the `vmrun`/`vmlaunch`/`vmresume`/`vmexit` asm stubs, EPT/NPT tables and invalidation, cap-space teardown sweeps, run-door exit encodings -- at `wave1/integration` tip `db82be8c4de7ea585aa685e893f82519d22093cf`. Verdict 0c/3M/3m/4n. Doc: `docs/tracku/AUDIT_VMX_WORLDSWITCH.md`. Pin: `r_audit_vmx_worldswitch`.
| F-VWS-1 | M | SVM host-save area (VMSA) is allocated zeroed (`SvmPage::new_zeroed("svm-hsave")`) and never populated beyond the stub's `vmsave` subset -- on #VMEXIT hardware restores host RIP/RSP/RAX/CR0/CR3/CR4/EFER/RFLAGS/GDTR/IDTR/segments/DR6/DR7/PAT/DEBUGCTL/XCR0 from the VMSA, all zero -> first exit on silicon is a fatal platform fault | kernel/src/arch/x86_64/svm.rs:322-326 + svm.rs:1793-1795 + svm.rs:1665-1760 (svm_vmrun_stub) | fix-w25-vmx-worldswitch | MERGED (PR #792) |
| F-VWS-2 | M | VMX world-switch leaves guest-programmed DR7/DR0-3/DR6 and CR8 live into host context: proc mask omits MOV-DR + CR8-load/store exiting and no save/restore wraps `vmlaunch_entry`/`vmresume_entry` (no HOST_DR7 field exists) -> guest debug breakpoints armed in ring 0, host LAPIC TPR clobbered | kernel/src/arch/x86_64/vmx.rs:1579-1593 (proc mask) + vmxrun.rs:1031-1049 + vmx.rs:1838-1903,1907-1948,2955-2992 (stubs) | fix-w25-vmx-worldswitch | MERGED (PR #792) |
| F-VWS-3 | M | no xstate switching either direction: zero fxsave/xsave/xrstor/xsetbv/pkru handling in vm*/vmx*/svm*; guest inherits host FPU/SSE/AVX each entry (leak) and loses its own on each exit round-trip; guest `xsetbv`/`wrpkru` land on live XCR0/PKRU -> host xsave image + PKU corruptible | kernel/src/arch/x86_64/vmx.rs:1907-1948 + svm.rs:1665-1760 (GPRs only); absence verified across kernel/src/vm.rs + vm/ + vmxrun.rs | fix-w25-vmx-worldswitch | MERGED (PR #792) |
| F-VWS-4 | m | VMX guest EFER/PAT/DEBUGCTL are door-shadows: entry controls desired=0 (no LOAD_EFER/LOAD_PAT/debugctl bits) and exit controls arm only HOST_ADDRESS_SPACE_SIZE (no SAVE/LOAD_EFER, no PAT save/load) -> fields never committed to hardware; guest always runs on host EFER; `sync_ia32e_entry_bit`, the W20 PAE predicate and the W21 wrmsr gate compose over the uncommitted field; SVM's VMCB EFER is hardware-loaded (cross-backend divergence) | kernel/src/arch/x86_64/vmx.rs:1598-1607 + vmx.rs:2760-2790 + vmx.rs:2576-2589 + vmxrun.rs:941-946,1245-1270 | fix-w25-vmx-worldswitch | MERGED (PR #792) |
| F-VWS-5 | m | guest CR2 lifecycle incomplete: `write_cr2(cr2)` restores the `reported_pf_qual` shadow pre-entry, but host CR2 is never saved/restored (post-exit CR2 carries the guest fault address into host context) and a guest `mov cr2` (unintercepted) is overwritten by the stale shadow on the next entry | kernel/src/arch/x86_64/vmxrun.rs:1034,1046 + vmxrun.rs:1462-1465 + vmx.rs:2185 (write_cr2, no read_cr2 consumer) | fix-w25-vmx-worldswitch | MERGED (PR #792) |
| F-VWS-6 | m | INIT/SIPI re-entry authors no architectural state: `init_vcpu_delivery` clears bookkeeping + sets `wait_sipi`/`init_pending` but never rewrites the sreg image; the SIPI phase only clears `wait_sipi`; `reset_init_delivery` clears interruptibility/activity/pending_debug only -- the next first_entry re-applies the pre-INIT door image (stale RIP, not the INIT reset state nor the SIPI vector target) | kernel/src/vm.rs:2037-2053 + vm.rs:3957-3963 + cap/space.rs:12300-12311 + vmxrun.rs:243-248,297-300 + svm.rs:1118-1124 | fix-w25-vmx-worldswitch | MERGED (PR #792) |
| F-VWS-7 | n | VPID is hard-coded 1 for every VMCS and INVVPID is never issued anywhere -- correctness rides on EPTP-context tagging plus the fail-closed retired-root INVEPT; the assumption is unpinned | kernel/src/arch/x86_64/vmx.rs:1684 (+ no `invvpid` in tree) | fix-w25-vmx-worldswitch | MERGED (PR #792) |
| F-VWS-8 | n | `pause_pending`/`init_pending` are consumed before the entry outcome is known: a flagged vmlaunch (`status != 0` -> ProbeFailed) drops `pause_pending` silently -- the `Vcpu::pause` contract leaks on the entry-fail edge (`init_pending` self-heals via `first_entry`) | kernel/src/arch/x86_64/vmxrun.rs:297-310 + vmxrun.rs:1051-1111 | fix-w25-vmx-worldswitch | MERGED (PR #792) |
| F-VWS-9 | n | host SYSENTER_CS/ESP/EIP authored as literal 0 in `configure_vmcs_host_state` -- host SYSENTER triple reads 0 after every VM-exit (latent: no host consumer today, but any future sysenter path exits to RIP=0/CS=0) | kernel/src/arch/x86_64/vmx.rs:1548-1550 | fix-w25-vmx-worldswitch | MERGED (PR #792) |
| F-VWS-10 | n | `handle_vmexit` takes a locked `serial_println!` on EVERY exit while running on the dedicated 4KiB vmx stack in the IRQ-masked window -- per-exit fmt latency + global serial serialization on a headroom-thin stack | kernel/src/arch/x86_64/vmx.rs:1807-1813 + vmx.rs:2450-2459 | fix-w25-vmx-worldswitch | MERGED (PR #792) |

## rev-w25-fix-fault-entry findings (hostile re-verification of the merged F-FE heal chain, PR #780 merge `0a725f294`; verdict REVISE 0C/1M/0m/5n)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-FER-1 | M | `copy_to_user` never `stac`s under SMAP: the merged heal armed the write door's epoch/redirect contract and left a tail `test {smap}/jz/clac`, but the `rep movsb` runs with AC=0 -- on SMAP-active hardware (the CR4.SMAP this same merge enables) every unbuffered user-VA copyout faults into the armed redirect and returns Err deterministically (write_recv_output legacy path, notification copyout, fault-snapshot copyout). TCG-invisible (smap_active()==0). Comment claims parity with copy_from_user's bracket -- false; the tail clac drops an AC the fn never raised | kernel/src/mm/usercopy.rs:203-277 (vs :146-151 read door) + callers kernel/src/syscall/helpers.rs:437,523,589 | corr-w25-fix-fault-entry-rev | MERGED (PR #789) |
| F-FER-2 | n | residual F-IRQ-7 class: locked `serial_println!` on the kernel legs of #DE/#DB/#BP/#OF/#BR/#UD/#TS/#NP/#SS/#MF/#AC/#XM/#VE + unhandled_interrupt -- a synchronous fault inside a SERIAL hold wedges with no record (unhandled's print also precedes the new <32 fail-closed halt) | kernel/src/arch/x86_64/interrupts.rs:104-105,120,149,155,162-166,179-197,330-338,354-360,370-376,695,712-716,746-749,755,764-768 | corr-w25-fix-fault-entry-rev | MERGED (PR #789) |
| F-FER-3 | n | inherited two-hold peer consult: `handle_user_fault`'s Delivered arm stamps last_delivered under hold 1 (`send_fault`) then re-acquires CAP_SPACE for `take_last_delivered` under hold 2 -- a racing send-side call between holds clears/rewrites the peer -> `commit_pending_ipc` generation re-verify refuses -> the already-popped receiver wedges BlockedOnReceive off-queue (fail-closed; identical shape at base ba94bf018, re-carried by the merge; ordinary sends consume the peer inside one hold) | kernel/src/arch/x86_64/interrupts.rs:879-881,907-910 + kernel/src/cap/space.rs:13596-13632 | corr-w25-fix-fault-entry-rev | MERGED (PR #789) |
| F-FER-4 | n | `fastpath_armed` (gs:[128]) is never cleared -- the consume leg and entry backstop clear only `fastpath_rx_idx` (gs:[112]); benign under the destroy side's 3-way consult, but the "disarm the committed-fastpath marker" comments name the cleared field loosely and a future 1-field consult would mis-fire | kernel/src/arch/x86_64/syscall.rs:170,295,332-342,825-832,1136-1142,1409-1415 | corr-w25-fix-fault-entry-rev | MERGED (PR #789) |
| F-FER-5 | n | redirected #GPs are silent: the #GP redirect arm returns with no record (no EMERG emit, no record_page_fault) while the #PF twin emits `[#PF-EMERG]` + `record_page_fault()` for the identical recovered class; the in-source comment still claims "unconditional print to catch ALL #GP faults" -- false for the recovered class | kernel/src/arch/x86_64/interrupts.rs:528-537,539-542 vs :597-605,622 | corr-w25-fix-fault-entry-rev | MERGED (PR #789) |
| F-FER-6 | n | `pending_fault` is a single slot: a second `send_fault` before any receive overwrites the unconsumed record -- a shared handler endpoint silently drops the displaced notification (the faulted thread stays parked Faulted and its snapshot stays TCB-readable; disclosed single-slot design, pinned so the boundary is deliberate) | kernel/src/ipc/endpoint.rs:54-61,1331-1365 | corr-w25-fix-fault-entry-rev | MERGED (PR #789) |

### w25-audit-pmm-cdt
Record-only deep static audit of physical-frame accounting + untyped retype + CDT/revocation (`kernel/src/mm/{pmm,frame}.rs`, `kernel/src/cap/{untyped,cdt,cnode,capability,space}.rs` -- buddy allocator + allocated-frame detector, frame lifecycle single-ownership, untyped watermark carving, CDT derive/revoke/generation machinery, dma_ref_count pairing, destruction ordering, allocation-failure atomicity) at `wave1/integration` tip `991a48ce96780c3d9373b77f09bb03fe4ffc5b13`. Verdict 0c/1M/2m/2n. Doc: `docs/tracku/AUDIT_PMM_CDT.md`. Pin: `r_audit_pmm_cdt`. Survives the landed F-VS-1..10 / F-UR-* / F-CNODE-1-* / F-CS-* / F-EXP-REV-1 / F-DMA-4 heals.
| F-PC-1 | M | PMM `free()` bypasses EVERY check for frames in managed-but-uncovered segments when the detector partially carved: `cover_index`->None then `else if self.detector_disabled && free_list_contains` is gated on the GLOBAL flag (false after `carved>0`), so the documented uncovered-segment fallback walk never runs -- a double-free inside an uncovered segment is accepted, pushed twice, and `allocate()` double-issues the range (cross-owner aliasing). Trigger: any managed segment whose nibble carve is refused (span map order >= MAX_ORDER ~32GiB contiguous, or finalize-time OOM) beside a carved one | kernel/src/mm/pmm.rs:1136 + pmm.rs:934-958 + comments :916-918/:1114-1117 | fix-w25-pmm-cdt | MERGED (PR #791) |
| F-PC-2 | m | `range_managed`/`cover_index` membership oracle uses unchecked `addr + size` -- a free near u64::MAX wraps the end to ~0 and passes `addr >= s && end <= e`; the nibble index `(addr-seg_start)/PAGE` then reads/writes far OOB (wild byte read via `nibble_at`, conditional wild write via `mark_block`/`set_nibble`) and a wild phys can land on a free list. Reached via corrupt records or a future caller; same class F-CLASS-2-3 healed in is_address_in_usable_ram | kernel/src/mm/pmm.rs:780 + pmm.rs:789 (+ mark_block :830) | fix-w25-pmm-cdt | MERGED (PR #791) |
| F-PC-3 | m | buddy coalescing merges across managed-segment boundaries: `free()` merges `current_addr.min(buddy)` whenever `remove_free` finds the buddy -- no segment check -- manufacturing straddler blocks that contradict the `range_managed` "can never straddle" contract; a straddler is unmarkable (cover_index None -> silent skip), unfreeable (range_managed -> NotOwned), and its frames stay nibble-0 while allocated -- permanent leak + diverged detector | kernel/src/mm/pmm.rs:1144-1157 + :774-776 + :830-835 | fix-w25-pmm-cdt | MERGED (PR #791) |
| F-PC-4 | n | dma_ref_count imbalance masking: all decs are `saturating_sub(1)` (over-dec clamps at 0 silently -- under-reported pin lets a frame free while a stale mapping names it), inc/dec sites sit under `if let Some(frame)` guards that skip the update unlogged (the :9183 install arm can commit a SharedDmaInstall with NO retention), and `dma_domain_unmap` removes the record (:6156) BEFORE the dec (:6161) so a frame-miss Err strands the signal | kernel/src/cap/space.rs:6161,6258,9183,11397,17540 + :6156-6161 ordering | fix-w25-pmm-cdt | MERGED (PR #791) |
| F-PC-5 | n | `unmanage_range` overflow arm (managed list full at 64) keeps the carved detector-map pages `managed` -- a stray/buggy free of map memory passes every check (nibbles recorded order+1), clears and lists the live nibble array, and reissue writes corrupt the detector's own records for the segment -- the "accepted once" comment understates a persistent self-corruption | kernel/src/mm/pmm.rs:862-884 | fix-w25-pmm-cdt | MERGED (PR #791) |

### rev-fix-pmm-cdt findings (hostile re-verification of the merged F-PC-1..5 heal chain, PR #791 merge `886bf0321`; verdict REVISE 0c/0M/1m/1n)
| F-PC-REV-1 | m | the F-PC-1 uncovered/degraded fallback oracle is a point query on the freed block's BASE page (`free_list_contains(addr)`) -- it can refuse only what the free list itself disproves; interior-page frees of live allocations, wrong-order frees at a live base, and coverage-boundary straddlers inside one managed segment are accepted, pushed, and reissued by `allocate()` (F-PC-1 aliasing class behind the weaker degraded oracle) | kernel/src/mm/pmm.rs:1173 + :1178-1184 + free_list_contains :669-688 + mark_block :853-858 | corr-w25-fix-pmm-cdt-rev | MERGED @8766b231b |
| F-PC-REV-2 | n | `dma_domain_map` commits the mapping row before the fallible frame retain -- a frame-miss Err strands a phantom row: the domain's IOVA wedges and a later unmap/teardown decs a never-retained frame (spurious floor diagnostic); defensive arm only under CAP_SPACE hold | kernel/src/cap/space.rs:6049 + :6058-6060 | corr-w25-fix-pmm-cdt-rev | MERGED @8766b231b (record) |

### w25-audit-cap-lifecycle
Record-only deep static audit of the capability space lifecycle + object graph consistency (`kernel/src/cap/**` -- capability.rs, cnode.rs, cdt.rs, untyped.rs, space.rs; mint/copy/move/mutate/revoke/delete paths, CNode slot management and recycling, CDT/derivation-tree consistency, object_ref handle stability and reuse, rights-narrowing enforcement vs stored rights, cross-space operations, garbage/zombie reclamation, and the SYS_RETYPE / CNODE_* / SYS_SIGNAL door arms in `kernel/src/syscall/mod.rs`) at `wave1/integration` tip `8c70f7109c94e408bd2d8c2dcc48098ad8c35f59`. Verdict 0c/0M/2m/4n. Doc: `docs/tracku/AUDIT_CAP_LIFECYCLE.md`. Pin: `r_audit_cap_lifecycle`. Survives the landed F-UR-*/F-UR-REV-*/F-CNODE-1-*/F-CS-*/F-CFX-REV-*/F-CAP-1-*/F-EXP-REV-1/F-TCB-1-4 heals; F-PC-1..5 boundary honored.

## rev-w25-fix-vmx-worldswitch findings (hostile re-verification of the merged F-VWS heal chain, PR #792 merge `170961d5c`; verdict REVISE 0c/0M/2m/1n)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-VWS-REV-1 | m | host CR3 is snapshotted once per backend and never refreshed: SVM `populate_hsave` writes VMSA.CR3 at BSP enable (the stub's per-entry dynamic writes cover only RIP/RSP; VMSAVE does not cover CR3) and VMX `VMCS_HOST_CR3` is written inside first_entry-only `configure_vmcs_host_state`, while the scheduler's per-thread `mov cr3, pending.new_vspace` means caller CR3 varies -- a SYS_VCPU_RUN from a divergent vspace on an armed backend exits onto the first-captured tables and host code runs on the wrong user half until the next context switch (kernel half canonical; no door check refuses the divergent caller) | kernel/src/arch/x86_64/svm.rs:2125 (populate) + svm.rs:1748-1750 (stub writes only 0x5d8/0x578) + kernel/src/arch/x86_64/vmx.rs:1578 + kernel/src/arch/x86_64/vmxrun.rs:258 (first_entry gate) + kernel/src/sched/scheduler.rs:6312 | corr-w25-fix-vmx-worldswitch-rev | MERGED @51848a8ff |
| F-VWS-REV-2 | m | live XCR0/PKRU still cross the switch: the F-VWS-3 fxsave mirror covers the FXSAVE footprint only and no xsetbv/wrpkru intercept is armed on either backend, while host `fpu_save`/`fpu_restore` run `xsave64`/`xrstor64` under `xsave_enabled_mask()` = live XCR0 at every thread switch -- a guest xsetbv shrink survives the exit and silently reshapes host FPU saves (the audit's F-VWS-3(c) leg with a real host consumer; fix doc discloses the intercept gap) | kernel/src/arch/x86_64/vmxrun.rs:1030-1080 + kernel/src/vm.rs:3684-3695 (fxsave-only windows) + kernel/src/arch/x86_64/context.rs:401-408,433,443-451,462-471 | corr-w25-fix-vmx-worldswitch-rev | MERGED @51848a8ff |
| F-VWS-REV-3 | n | SVM VMSA.RFLAGS is the enable-time snapshot (`svm_read_rflags()` once inside populate_hsave; never refreshed -- VMSAVE does not cover RFLAGS) and #VMEXIT restores host RFLAGS from it: a capture with IF=1 (normal syscall-dispatch posture) leaves the post-STGI half of `svm_vcpu_run`'s without_interrupts window (fxsave/fxrstor/DR mirror + lapic_exit_vector) interruptible -- the stub itself is GIF-fenced (CLGI/STGI), so the exposure is the closure tail, not the exit asm (VMX has no twin: VM-exit forces RFLAGS := 0x2) | kernel/src/arch/x86_64/svm.rs:2127 (populate) + svm.rs:1748-1750,1781-1808 (stub omits 0x570; GIF-fenced) + kernel/src/vm.rs:3669-3696 | corr-w25-fix-vmx-worldswitch-rev | MERGED @51848a8ff |
| F-CL-1 | m | `ioport_ranges_for_root` counts every top-level `IoPort` cap with NO `cap_edge_valid`/`cap_names_live_object` gate -- a dead-edge zombie cap (produced whenever an edge dies outside the two global sweeps, e.g. orphan_sweep's standalone CNode drains at space.rs:1685/1846/6629 via free_residual_object's edge revokes) keeps granting `allowed_io_ranges` to the holding thread; every `recompute_ioport_ranges` re-derives the grant from the zombie verbatim, so the stale authority is sticky until an unrelated revoke/destroy sweep clears the slot | kernel/src/cap/space.rs:12716-12738 + kernel/src/syscall/mod.rs:8889-8901 (recompute) + kernel/src/sched/tcb.rs:630 (allowed_io_ranges) | fix-w25-cap-lifecycle | MERGED @220b4f1c7 |
| F-CL-2 | m | `insert_derived_cap` leaks its freshly derived CDT node when `insert_cap_slot` fails -- the only derive-and-install site that does not revoke the edge on the error arm (compare retype covered/plain arms space.rs:3469-3512, mint/copy rollback, IPC deposit unwind 13294-13326); masked today because the sole caller `device_claim` unwinds via the anchor cascade (space.rs:4508), so the leak is latent -- a permanent allocated+valid CDT node per occurrence, MAX_CDT_NODES=6144 exhaustion vector | kernel/src/cap/space.rs:4061-4074 | fix-w25-cap-lifecycle | MERGED @220b4f1c7 |
| F-CL-3 | n | `insert_cap_slot` live-gen tripwire refuses insert only when the named registry slot is OCCUPIED by a different generation -- `live_gen == None` (empty slot, dead object) admits a cap with any `object_gen`, installing a corpse cap that occupies the slot (blocks `destination_slot_is_empty`) while naming nothing; production-unreachable today (object death requires all naming caps dead-edge -> swept), test-surface reachable; latent funnel hole if a door ever hands untrusted object_gen | kernel/src/cap/space.rs:2601-2632 (`if let Some(live_gen) = live_gen` arm) | fix-w25-cap-lifecycle | MERGED @220b4f1c7 |
| F-CL-4 | n | MOVE/REVOKE decode the cap pointer as a flat `usize` root-slot index (`usize::try_from(source_cptr)` / `usize::try_from(target_cptr)`) while COPY/MINT/RETYPE/IPC-window resolve full cptr paths via `lookup_slot_cap`/`resolve_dest_cnode` -- caps nested in child CNodes are unreachable by MOVE/REVOKE; deep cptrs fail closed (>=4096 -> out of range), never mis-resolve; contract asymmetry -- a subtree anchor parked in a child CNode cannot be revoked/moved at all | kernel/src/cap/space.rs:12623,12749 + kernel/src/syscall/mod.rs:3756-3850 door arms | fix-w25-cap-lifecycle | MERGED @220b4f1c7 |
| F-CL-5 | n | `caller_has_tcb_write_cap_for_vspace` scans only the caller's TOP-LEVEL root slots (`root_cnode.get(slot_idx)`) -- a Tcb+WRITE cap parked in a child CNode is invisible to the vspace-decode authorization scan; fail-closed direction (denies authority the caller legitimately holds, never grants) -- functional bound, not a hole | kernel/src/cap/space.rs:14365-14418 | fix-w25-cap-lifecycle | MERGED @220b4f1c7 |
| F-CL-6 | n | `free_residual_object`'s CNode drain pushes reclaim candidates into a 512-bound `heapless::Vec` with `let _ = drained.push(...)` -- a CNode holds up to 4096 caps, so a fat drained CNode silently drops up to ~3584 candidates; `mark_orphan_work` still fires and the orphan sweep refinds every dropped object (deferred-reclaim bound, not a leak), but the drain's own accounting is silently smaller than reality | kernel/src/cap/space.rs:16144 (vec bound),16200 (silent push) | fix-w25-cap-lifecycle | MERGED @220b4f1c7 |

### rev-corr-vmx-ws findings (hostile re-verification of the merged F-VWS-REV-1..3 heal chain, PR #799 merge `51848a8ff`; verdict SOUND 0c/0M/0m/3n/1nn)

All three heals verified REAL on the merged bytes (per-entry `vmwrite_checked(VMCS_HOST_CR3, read_cr3(), "host_cr3")` in `configure_vmcs_execution_controls` at vmx.rs:1758-1766, called unconditionally at vmxrun.rs:235 before the `first_entry` gate so vmlaunch AND vmresume both ride it; SVM stub per-entry `mov rcx, cr3` -> `mov [rax + 0x550], rcx` and `pushfq`/`pop rcx`/`and ecx, 0xfffffdff` -> `mov [rax + 0x570], rcx` between the RIP write and host-VMSAVE; gated `context::xcr0`/`xcr0_write`/`pkru`/`pkru_write` captured pre-entry and restored first post-exit inside both vmxrun closures and `svm_vcpu_run`'s without_interrupts window, with no `return`/`?` leg between exit and restore). Merge byte-honest: tip->merge delta = 12 records/junction files, zero kernel/src graft; pin files carry only the disclosed census re-aim. Recorded observations below are record-only (n/nn) -- no defect, no corr lane queued.

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-VWS-CORR-REV-1 | nn | ambient lifecycle reds on the reviewed pin family at tip: `corr_defect_pins_verbatim` asserts the pre-merge `| OPEN |` row tails the integrator flips at merge (designed lifecycle), and `corr_census_cells_live` asserts merge-tip literals since drifted by PR #800's `| audit-ipc-threads |` row (+1 TRACK-U row); the identical class sits on sibling `r_corr_w25_fix_pmm_cdt_rev` (1 red) and `r_rev_fix_vmx_worldswitch` (1 red, ambient census) -- universal post-merge drift, not a heal defect | kernel/tests/r01a-host/src/r_corr_w25_fix_vmx_worldswitch_rev.rs + r_rev_fix_vmx_worldswitch.rs | -- (ambient) | OPEN (record) |
| F-VWS-CORR-REV-2 | n | populate_hsave still seeds `VMCB_SAVE_RFLAGS` from unclamped `svm_read_rflags()` -- a capture with IF=1 is possible at enable; the stub's per-entry `and ecx, 0xfffffdff` write at svm_vmrun_stub always overwrites it before the first vmrun, so no #VMEXIT can ever restore an IF=1 RFLAGS (the defect pin's `clamped` arm stays open -- the heal took the `stub_writes` arm) | kernel/src/arch/x86_64/svm.rs:2127 (populate) + svm.rs:1758-1764 (per-entry write) | -- (record; superseded per entry, zero exposure) | OPEN (record) |
| F-VWS-CORR-REV-3 | n | `configure_vmcs_host_state` retains its first_entry-gated `VMCS_HOST_CR3` seed write -- now shadowed by the unconditional per-entry write in `configure_vmcs_execution_controls` that runs earlier in the same `vcpu_run`; same value from the same thread, so the seed is redundant, never divergent | kernel/src/arch/x86_64/vmx.rs:1578 (seed) + vmx.rs:1758-1766 (per-entry) + vmxrun.rs:235 (call site) | -- (record; harmless shadowed write) | OPEN (record) |
| F-VWS-CORR-REV-4 | n | the pre-entry `context::xcr0_write(mask)`/`context::pkru_write(value)` in each window re-asserts the just-captured live pair -- semantically inert (the actual pin is the post-exit restore; a stale-at-capture value would be re-asserted as "host provision", unreachable since every window restores before leaving); documented honestly as the host-provisioned bound | kernel/src/arch/x86_64/vmxrun.rs:1050-1055,1091-1096 + kernel/src/vm.rs:3686-3693 | -- (record; intent-asserting write) | OPEN (record) |

### w25-audit-ipc-threads
Record-only deep static audit of the IPC + thread-lifecycle spine (`kernel/src/ipc/**` endpoint/notification/buffer/message, `kernel/src/sched/**` scheduler + tcb state machine, send/recv/call/reply/reply_recv/nb* + SIGNAL/WAIT + TCB_SUSPEND/RESUME/DELETE + PROCESS_EXIT door arms in `kernel/src/syscall/mod.rs`, cap-space IPC consult/remove/deposit-commit interiors in `kernel/src/cap/space.rs`) at `wave1/integration` tip `4ece2db3b`. Verdict 0c/2M/2m/0n. Doc: `docs/tracku/AUDIT_IPC_THREADS.md`. Pin: `r_audit_ipc_threads`. Survives the F-IPC-1/F-IE-1 / F-SYS2-1,5,6 / F-FE-*/F-FER-* / F-SCHED-* / F-VSM-REV-2 heals; F-IE-3 bounded OPEN.
| F-IT-1 | M | suspend+resume of a reply-waiting CALL client reports a phantom success and leaks the pairing: suspend's commit-evidence gate skips the cancel arm when `reply_thread` stands, `resume_thread_inner` performs no IPC consult, the resumed SYS_CALL door consumes no flag and returns the raw `frame.rax` (saved syscall number) as the reply word0; `reply_thread` stays armed on a Running thread and `reply_owed` strands on the server -- a later server reply is dropped silently at the discard arm, while a server teardown skips the Running client and leaves a bare-index binding that can arm `ipc_reply_lost` on an unrelated future wait when the dead server's idx is reused | kernel/src/sched/scheduler.rs:3978 + 4096-4110 + 3455-3470 + kernel/src/syscall/mod.rs:383-394 + 5277-5290 | fix-w25-ipc-threads | MERGED @8a5974105 |
| F-IT-2 | M | `reply_owed` is a single-slot bare-index debt silently overwritten by the next call pairing: all six `tcb.reply_owed = Some(...)` assign sites are unconditional (no `reply_owed.is_none()` gate anywhere), so a server that consumes a second call's pairing while a debt stands redirects the owed reply -- payload + deposited caps land on the wrong client and the displaced caller waits forever (no flag, no queue marker) | kernel/src/syscall/mod.rs:186,5226,5336,1203,1821,5893,6245 + consume at :345-349 | fix-w25-ipc-threads | MERGED @8a5974105 |
| F-IT-3 | m | SYS_RECV resume destructively takes `pending_ipc` (mod.rs:1323) BEFORE consulting `take_ipc_notified` (:1338): when both stand, the committed delivery -- message + cap slots already installed by the deposit leg -- is dropped with no error on either side; the mutual exclusion currently holds only via the pop-side `blocked_on` clear ordering (latent ordering assumption, unasserted) | kernel/src/syscall/mod.rs:1323-1338 + kernel/src/sched/scheduler.rs:3403-3416 | fix-w25-ipc-threads | MERGED @8a5974105 |
| F-IT-4 | m | pop-family truncation arm: a queue node whose `ThreadEntry` is erased mid-queue writes BOTH `head = None` AND `tail = None`, orphaning every live waiter behind it (never popped, never woken) and leaving stale prev/next/blocked_on residue the next push splices against; asymmetric with the foreign-bound arm which sheds only the head cursor | kernel/src/ipc/endpoint.rs:547-549 + 778-781 (the erased-entry else arms; sibling skip/advance arms' head+tail writes are legit last-node empties) + kernel/src/ipc/notification.rs:277-279 | fix-w25-ipc-threads | MERGED @8a5974105 |

## rev-w25-fix-cap-lifecycle findings (hostile re-verification of the merged F-CL-1..6 heal chain, PR #797 merge `220b4f1c7`; verdict REVISE 0c/0M/2m/1n)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|

### rev-corr-pmm-cdt findings (hostile re-verification of the corr-w25-fix-pmm-cdt-rev merge, PR #800 merge `8766b231b`; verdict SOUND 0c/0M/0m/2n)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-PC-CORR-REV-1 | n | the healed `free()` doc's residual line still claims wrong-order frees are "not order-verified" and "remain a caller contract" unconditionally -- falsified for every decided-detector path (the covered arm's `recorded_order` -> OrderMismatch since the fix merge; the `degraded_orders` record at `degraded_free_gate` since this heal); the claim survives only for pre-finalize allocations | kernel/src/mm/pmm.rs:1319-1321 (doc above `pub fn free`) | corr-w25-pmm-freedoc (rev-corr-pmm-cdt) | MERGED |
| F-PC-CORR-REV-2 | n | merge-caused collateral pin reds unre-aimed at the merged tip: `fix_pc4_dec_floor_diagnostic` still asserts `Self::dma_ref_dec(` site census == 4 while the heal legitimately carries 7 (the three `dma_domain_map_retain_unwind` sites), and `corr_defect_pins_verbatim` still asserts the ledger rows contain `OPEN` (integrator stamped MERGED); the merge message's "corr pin 7/7 green" cites lane-tip evidence, false at the merge commit | kernel/tests/r01a-host/src/r_fix_w25_pmm_cdt.rs + r_corr_w25_fix_pmm_cdt_rev.rs | integrator (merge-rev-corr-pmm-cdt): dec census 4->7 + OPEN->MERGED re-aimed | MERGED |


### rev-audit-ipc-threads findings (hostile re-verification of the merged w25-audit-ipc-threads audit + F-IT-1..4 heal chain, audit PR #798 merge `628049c2c` / heal PR #801 merge `8a5974105`; verdict REVISE 0c/1M/1m/0n)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-ITA-REV-1 | M | the F-IT-2 heal covers only the slowpath: the `rax==33` SYS_CALL fastpath pairing in `try_fastpath_lookup` still installs `receiver_entry.tcb.reply_owed = Some(current_idx)` unconditionally -- `gate_reply_owed`/`resolve_displaced_reply_debt` live only in syscall/mod.rs, so a bare CALL (`r15==0`, no caps) silently overwrites a standing debt (wrong-client reply, displaced caller waits forever); the audit's coverage table named only `interrupts.rs ~991` as the arch surface, the 1444-line fastpath door impl was never walked | kernel/src/arch/x86_64/syscall.rs:731 (install) + :205/:313 (door wiring) + gates :553-620 | corr-w25-ipc-pairing (queued; rev-audit-ipc-threads) | MERGED |
| F-ITA-REV-2 | m | ready-queue twin of F-IT-4: `remove_from_ready_queues_inner` early-returns when the linked node's ThreadEntry is erased, leaving the dead node as `queue.head`; `pick_next_inner` resolves head to `next=None` -> `runnable=false` -> remove no-ops -> level permanently masked (live waiters behind it starve, `ready_count` leaks); the audit's pop sweep covered only the IPC wait/send/recv/notify queues | kernel/src/sched/scheduler.rs:1700-1702 (unlink early-return) + :2047-2081 (pick_next stall) | corr-w25-ipc-doors | MERGED |

### rev-fix-ipc-threads findings (hostile re-verification of the merged F-IT-1..4 heal chain, PR #801 merge `8a5974105`; verdict REVISE 0C/0M/4m/1n)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-IT-REV-1 | m | the displaced reply-waiter is torn but never woken: `resolve_displaced_reply_debt` clears `reply_thread`, zeroes `ipc_deadline`, arms `ipc_reply_lost` when `pending_ipc.is_none()`, and returns -- no `unblock_thread_if_generation`, no woken collection (the sibling teardown `wake_reply_waiters_of` collects BlockedOnReceive waiters and unblocks post-hold). A queue-less BlockedOnReceive displaced client sleeps forever: pairing torn so no reply routes, flag armed but undeliverable, deadline disarmed so its own timeout escape dies too. For a bounded waiter the heal strictly worsens; for an unbounded one the audited wait-forever impact is retained verbatim -- the fix doc's "typed error replaces an indefinite wait" is false for this class | kernel/src/syscall/mod.rs:242-251 (+ call sites :200, :657, :681, :1283, :1914, :5373, :5544, :6019, :6382) vs kernel/src/sched/scheduler.rs:3433-3480 | corr-w25-ipc-pairing | MERGED |
| F-IT-REV-2 | m | the universal "every reply_owed install rides gate_reply_owed" claim fails on the live arch fastpath: `try_fastpath_lookup` is wired into the `syscall_entry` asm and its CALL arm installs `receiver_entry.tcb.reply_owed = Some(current_idx)` unconditionally -- a fastpath CALL to a receiver already owing a reply clobbers the standing debt with no gate and no displaced resolve; the old client keeps `reply_thread` armed with deadline intact (the timeout escape survives, unlike F-IT-REV-1) but the reply can never be routed. The :1328 install is into an already-`take()`n slot and the ~20 `Some(reply_idx)` writes are take/restore preserves -- only :731 is a live ungated install | kernel/src/arch/x86_64/syscall.rs:731 (+ :205/:313 live wiring; :897 take; :1328 gate-equivalent) | corr-w25-ipc-pairing | MERGED |
| F-IT-REV-3 | m | SYS_TCB_START admits Suspended->Ready with no IPC consult -- the second door to the Ready mark the F-IT-1 heal does not cover: suspend parks a reply-waiter with `reply_thread` armed and `ipc_wait_cancelled` deliberately unarmed (commit-evidence gate :3975-3981); `start_thread_inner` accepts Suspended (:4604), marks Ready (:4608) and enqueues with no consult; the consume tail then falls to `read_volatile(&frame.rax)` returning the saved syscall number as word0 (the audited phantom) while `reply_thread` rides a Running thread. Every other Suspended->Ready door is gated or cannot carry a pairing (configure_user_thread Inactive-only; fault policies Faulted-only; unblock admits BlockedOn* only; fastpath marks consume their pairings) | kernel/src/sched/scheduler.rs:4596-4612 + :3975-3981; door kernel/src/syscall/mod.rs:3692-3723; consume tail mod.rs:5385-5398 | corr-w25-ipc-doors | MERGED |
| F-IT-REV-4 | m | `resolve_displaced_reply_debt` carries no generation check on the displaced idx -- it gates only on `reply_thread == Some(server_idx)`: a stale `reply_owed` naming a slot since reincarnated as the new caller self-tears that caller's just-armed pairing on the pair-first arms (pair_pending_call :179 arm -> :191-200 gate+resolve; REPLY_RECV :5997 -> :6015-6021 and :6348 -> :6378-6384); the caller parks BlockedOnReceive, flag armed, never woken, while `reply_owed` names it and the reply leg's identity check refuses the torn pairing. Bare-index debts are never generation-stamped; slot reuse is routine. The CALL arm resolves before pairing (:5373 -> :5380) and is safe | kernel/src/syscall/mod.rs:242-251 + :179-200 + :5997-6021 + :6348-6384 (safe-order contrast :5372-5380) | corr-w25-ipc-pairing | MERGED |
| F-IT-REV-5 | n | the F-IT-4 tail-ward reclaim walk is single-erasure-only: it stops at the FIRST node that is erased (`unwrap_or((None,false))`) or not bound-here (`if !bound { break }`), so a second dead or foreign-bound node anywhere head-ward still orphans the whole segment -- unreachable bound waiters are never popped nor woken. Bounded (0..MAX_THREADS, is_bound_here-gated) and correct for the single-erasure case the audit reported, but the "deepest LIVE bound node" claim holds only when the dead region is contiguous-to-tail | kernel/src/ipc/endpoint.rs:556-578, :816-838 + kernel/src/ipc/notification.rs:287-307 | corr-w25-ipc-doors | MERGED |
| F-CLR-REV-1 | m | the F-CL-2 unwind is site-local: five sibling derive-then-insert doors still stamp `cdt_node`/`cdt_gen` and call `insert_cap_slot` with NO `CDT.lock().revoke(cdt_node)` on refusal -- `vm_create` (:5792, outer rollback frees registry objects but never the edge), `dma_domain_create` (:5911, frees object not node), `vcpu_create` (:8067, same), `vm_derive_gmem` (:8139, tail-return map_err; node-only), `sharedframe_derive` (:8492, tail-return map_err; node leaks AND the freshly alloc'd SharedFrame registry object strands -- no object rollback at all); latent today (post-preflight refusals are kernel-bug-shaped) but the F-CL-3 gen gate is a new refusal arm one function below, so the omission is one arm from live -- MAX_CDT_NODES=6144 exhaustion vector, same class as F-CL-2 | kernel/src/cap/space.rs:5713,5853,7988,8092,8352 (stamp+insert sites :5792/:5911/:8067/:8139/:8492) | corr-w25-fix-cap-lifecycle-rev | MERGED |
| F-CLR-REV-2 | m | `caller_has_tcb_write_cap_for_vspace` replicates `cspace_reaches_cnode`'s DFS predicate verbatim -- NEITHER the Tcb+WRITE match nor the descent into CNode caps consults `cap_edge_valid`/`cap_names_live_object`, so a dead-edge Tcb+WRITE cap parked in a nested CNode still authorizes the door's vspace decode -- the same zombie-grant class F-CL-1 closed for IoPorts (there both predicates now gate the grant); residual not regression (pre-merge top-level scan had the identical predicate; the heal widened scope while preserving it); sticky delegation surviving revocation | kernel/src/cap/space.rs:14453-14530 (scan) + :3741-3795 (reference DFS) | corr-w25-fix-cap-lifecycle-rev | MERGED |
| F-CLR-REV-3 | n | `report.events` (`heapless::Vec<(CapType,u64,u8),256>`) is pushed at 8 sites via `let _ = report.events.push(...)` -- silent truncation at the 256 bound, the same silent-drop class F-CL-6 healed in the drain; no kernel consumer reads the journal today so the loss is diagnostic-only | kernel/src/cap/space.rs:15443 (bound) + push sites :11765,:16417,:16477,:16558,:17502,:17576,:17632,:17712 | corr-w25-fix-cap-lifecycle-rev | MERGED |

### w25-audit-space-doors

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-SD-1 | m | pre-insert refusal arms inside `vcpu_create` + `sharedframe_derive` leak the stamped CDT node: `derive_cdt_node` runs before the RegistryFull/`provision_vcpu_state`/`alloc_*` Err arms, and the F-CS-2 rollback inside `insert_cap_slot` only covers edges minted in-call -- every post-derive Err returns with a live, unreferenced CDT node (F-CLR-REV-1 mechanism on adjacent unhealed arms; the five named insert sites are healing on corr-w25-fix-cap-lifecycle-rev) | kernel/src/cap/space.rs:8064-8073 + 8514-8521 (derive :8065/:8514; arms :8069/:8073/:8095 + :8518) | corr-w25-space-doors | MERGED |
| F-SD-2 | m | sharedframe_map's claim-commit refuse arms drain the SLPT/FL hardware twins with `let _ =` discards -- a failed drain leaves a live DMA translation keyed to a tuple the ledger never recorded; `dma_domain_unmap` cannot reach it by tuple and only the domain's free sweeps it (F-DMA-4 zombie class on a different door -- the propagated-drain contract in `drop_shared_dma_record`/`sharedframe_dma_unbind` never reached these arms) | kernel/src/cap/space.rs:9085,9173,9178,9264,9280 | corr-w25-space-doors | MERGED |
| F-SD-3 | m | `sharedframe_dma_widen` + `narrow_shared_dma_claim` restamp the ledger to the new perm word first, then drain+replant each live install's hardware twin -- `let _ =` on the unmaps and `Err(_) => break` on the replants absorb every non-PermissionDenied failure while `replanted += 1` counts the ledger hit, so `Ok(n)` reports success while hardware diverges (stale row keeps wider perms on the narrow arm = silent over-grant; narrower on the widen arm) | kernel/src/cap/space.rs:10602,10659,11705,11751 + replant arms :10606-10625,:10663-10684 | corr-w25-space-doors | MERGED |
| F-SD-4 | n | `device_claim`'s post-install anchor re-read `.and_then(|c| c.get(anchor_slot)).ok_or(Err)` arm returns Err with the installed Authority anchor still in the caller's root slot and its root edge armed -- asymmetric with every other post-anchor arm which revokes the anchor subtree; unreachable today (the insert just committed the same slot under the same hold) but violates the door's own atomicity contract | kernel/src/cap/space.rs:4514-4519 | corr-w25-space-doors | MERGED |
| F-SD-5 | n | `create_root_cspace` installs its bootstrap cap sequence with `insert_cap_slot(..)?` -- a mid-door `?` leaves earlier `retype_chunk`/`alloc_object`/PMM allocations named by no cap and freed by nothing (registry slots occupied permanently, generation bumped); latent today -- every insert arm is unreachable on a fresh root | kernel/src/cap/space.rs:2975-3052 | corr-w25-space-doors | MERGED |
| F-SD-6 | n | irq/msi/dma-attach unwind legs discard hardware-revert results -- `let _ = configure_irq_shaped` in `unwind_irq_control_binding` + `let _ = release_msi_route` in `interrupt_msi_bind`'s three unwind arms + `let _ = detach_and_deprogram_device` in `dma_domain_attach_device`'s two post-commit arms: a failed revert leaves the vector's RTE/MSI route or the device's domain-context programming live beside a removed/absent record (bounded: masked+fixed shape, dedupe/provenance-gated) | kernel/src/cap/space.rs:5088,5417,5439,5454,7534,7570 | corr-w25-space-doors | MERGED |

### audit-vm-runloop (PR pending)

Record-only deep static audit of the VMM run-loop + instruction-emulation
interior and the `SYS_VM_*`/`SYS_VCPU_*` door arms -- the
`VcpuObject::run` entry/inject/exit folds on all three backends (`vm.rs`
ModelOnly + SVM arm, `arch/x86_64/vmxrun.rs` VMX arm), the in-kernel LAPIC
emulation commit path (`vm/guest_apic_runtime.rs` + `guest_apic.rs`), the
VMCB/VMCS guest-state writers (`svm.rs`/`vmx.rs`), and the door arms +
cap/space helpers (`syscall/mod.rs`, `cap/space.rs` create / inject /
reset / init / teardown). Verdict 0c/1M/2m/4n. Doc:
docs/tracku/AUDIT_VM_RUNLOOP.md. Pin: `r_audit_vm_runloop`.

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-VR-1 | M | `sync_regs_from_vmcs` runs BEFORE `advance_guest_rip`, so the parked `regs.rip` latches the fault RIP and the next entry's unconditional `apply_regs_to_vmcs` rewinds `VMCS_GUEST_RIP` -- every arm-advanced instruction (CPUID/HLT/IO/RDMSR/WRMSR/CR_ACCESS, the healed F-VXD-1 table) re-executes forever, and `VcpuReg::Nrip` reads answer the fault RIP against the written contract (`vmx.rs:3167-3171`, `vm.rs:3951`); introduced by the F-VXD-6 heal `3e6469b75` (audit-vmexit-dispatch boundary named -- that lane owns the dispatch TABLE, this defect is run-arm ordering); reachable via the shipped `vmm_smoke` loop which re-issues `vcpu_run` without a door `SET_RIP` | kernel/src/arch/x86_64/vmxrun.rs:1364 vs :1500-1503 (entry apply :273/:294) + vmx.rs:3157-3165,3166-3184 + vm.rs:4035-4038 | corr-w25-vmx-rip-order | MERGED |
| F-VR-2 | n | the SVM `VINTR` bookkeeping swallows `Vmcb` write errors via `let _ =` -- a refused `set_int_vector(0)`/`set_int_control(0)` leaves a delivered V_IRQ armed so the next entry re-injects the already-consumed vector (adjacent cousin of the healed F-VXD-6 swallowed-Err class) | kernel/src/vm.rs:3754-3755 | corr-w25-vcpu-pending-relatch | MERGED |
| F-VR-3 | n | the SVM arm consumes `init_pending`/`pause_pending` before entry and never relatches them on a refused entry -- any post-consume `?` Err or `VM_SVM_EXIT_INVALID` drops the door-committed INIT delivery and pause fold silently; the VMX arm relatches both (F-VWS-8 heal vmxrun.rs:1179-1191) | kernel/src/vm.rs:3542-3548,3631-3633 | corr-w25-vcpu-pending-relatch | MERGED |
| F-VR-4 | n | the ModelOnly arm consumes `staged_inject`/`staged_msr`/`staged_io` + the shared pending latch via `ptr::read`/`ptr::write` then discards them through `let _ = (...)` -- a door-committed vector vanishes uncounted (the W17 census contract covers only the hardware arms); `staged_inject_tail` is never consumed at all | kernel/src/vm.rs:2365-2450 | corr-w25-vcpu-pending-relatch | MERGED |
| F-VR-5 | m | `inject_dest`/`pending_dest`/`pending_vector` key on `table_slot` and are never scrubbed at vcpu teardown -- a designate or pending commit to a dying slot is inherited by a slot-reused vcpu (generation drop, `pending_own` matches the new vcpu's slot), or wedges the shared latch into permanent `InjectOccupied` until `SYS_VM_RESET` (`reset_delivery_epoch` is the only scrub surface, verified vm.rs:2004-2010) | kernel/src/cap/space.rs:17519-17530 vs kernel/src/vm.rs:1589-1633,3597-3602 | fix lane pending | OPEN |
| F-VR-6 | m | `guest_apic_runtime::observe` commits shadow side-effects (`eoi()` ISR retire :279, `send()` IPI delivery :325, config shadow writes) under the bus lock, drops it, then runs the only fallible step `reg_write(VcpuReg::Rip, next)?` :346 -- a SVM `set_guest_rip` Err propagates post-commit so the retry re-faults on the same store and double-delivers IPIs / double-retires the ISR (class-7 divergence: shadow committed while the real write was refused) | kernel/src/vm/guest_apic_runtime.rs:279-358 + vm.rs:2491 call site | fix lane pending | OPEN |
| F-VR-7 | n | `provision_vcpu_state` bumps `next_asid` before the fallible `VmcbPage::new_zeroed()` -- a refused `SYS_VCPU_CREATE` consumes an ASID with no object to retire it (bounded pool drain; the vcpu_create rollback frees the registry slot but not the ASID); F-CLR-REV-1-adjacent cousin inside `vm.rs`, not one of the five named space.rs sites | kernel/src/vm.rs:2950-2956 + cap/space.rs:8113-8116 | fix lane pending | OPEN |

### rev-corr-cap-lifecycle-rev findings (hostile re-verification of the corr-w25-fix-cap-lifecycle-rev merge, PR #807 merge `49c272388`; verdict SOUND 0c/0M/0m/0n)

Clean-records note: no new findings minted. Merge identity byte-clean -- two-parent shape (`7024cf132` integration / `79965b455` lane tip; merge-base `d298fd295`), the tip->merge kernel/src delta EMPTY (space.rs heal lands byte-verbatim), every other delta a records union surface or disclosed integrator re-aim; junctions (.gitignore/TRACK-U/lib.rs) drop zero content lines and the ledger's only removals are eight `| F-` rows re-resolved by the union (F-CLR-REV-1..3 stamped MERGED @49c272388, F-IT-1..4 stale-dups superseded, F-ISWR-2 superseded by the int-side @44415e001 stamp). All three heals re-derive REAL at merged tip `48e7b79ac` (re-cut once when PR #813 landed mid-lane): F-CLR-REV-1 all nine derive->insert doors carry `CDT.lock().revoke(cdt_node)` in the refusal arm incl. the sharedframe object rollback; F-CLR-REV-2 the nested DFS gates match+descent on `cap_names_live_object` + `cap_edge_valid` before both predicates; F-CLR-REV-3 `events_dropped: usize` names the truncation on all 8 sites. Rev pin 15/15 + corr pin 9/9 green via real literals. Merge-time census re-measured exact (rows 1,221 / decls 1,435 / sites 1,438 / loc 173,647). New-defect sweep over the heal machinery: clean. Adjacent pre-insert arms inside vcpu_create/sharedframe_derive remain OPEN under F-SD-1 (audit-space-doors), outside this merge's scope. Review doc: `docs/tracku/REV_CORR_CAP_LIFECYCLE.md`. Evidence: `kernel/logs/rev-corr-cap-lifecycle-rev/` + sidecar `kernel/logs/solo-integration/rev-corr-cap-lifecycle-rev.cmd.txt`. Pin: `r_rev_corr_cap_lifecycle_rev`.


### rev-corr-ipc-pairing findings (hostile re-verification of the corr-w25-ipc-pairing merge, PR #809 merge `95dfc054d`; verdict SOUND 0c/0M/0m/0n)

Clean-records note: no new findings minted. Merge identity byte-clean -- two-parent shape (`67da4698b` integration / `23c5b7151` lane tip; merge-base `a4e1f78b8` = corr-w25-ipc-doors merge PR #810), the tip->merge kernel/src delta EMPTY (all seven heal files land byte-verbatim and stay byte-identical to the review tip), every other delta (26 files) a records union surface or disclosed integrator re-aim; junctions (.gitignore/TRACK-U/lib.rs) drop zero content lines and the ledger's only removals are the four `| F-` rows re-resolved by the union (F-ITA-REV-1, F-IT-REV-1/2/4 stamped MERGED). All four heals re-derive REAL at merged tip `ec562162a`: F-ITA-REV-1/F-IT-REV-2 the fastpath busy-debt gate `if !receiver_entry.tcb.reply_owed.is_none() { return 0; }` sits in the eligibility gauntlet before the queue lock + pop (arch/x86_64/syscall.rs :658, install downstream :743); F-IT-REV-1 `resolve_displaced_reply_debt` collects the BlockedOnReceive displaced waiter in-hold and unblocks post-hold via `unblock_thread_if_generation` (gen re-verified inside the hold); F-IT-REV-4 every install stamps `reply_owed_gen` and the resolve re-verifies `tcb.generation == displaced_gen`. Rev pins green via real literals (rev-fix 13/13, rev-audit 14/14). Merge-time census re-measured exact (rows 1,225 / decls 1,439 / sites 1,450 / loc 173,897 / scope 22,102 / syscall-mod 9,872 / ipc 2,505). Merge->tip kernel/src confined to disclosed PR #812/#813/#815/#816/#817 heals. New-defect sweep over the heal machinery: clean (no ungated install, no unstamped debt read, no commit-stranded stash, wake discipline mirrors wake_reply_waiters_of). F-IT-REV-3/REV-5 remain the sibling corr-w25-ipc-doors lane's boundary (MERGED PR #810), outside this merge's scope. Ambient: the corr pin's decls census cell is red at tip (1_442 vs live 1_445) -- frozen-cell drift minted by later merges' re-aim coverage, not a defect of this merge. Review doc: `docs/tracku/REV_CORR_IPC_PAIRING.md`. Evidence: `kernel/logs/rev-corr-ipc-pairing/` + sidecar `kernel/logs/solo-integration/rev-corr-ipc-pairing.cmd.txt`. Pin: `r_rev_corr_ipc_pairing`.


### rev-corr-lsr-doccell findings (hostile re-verification of the corr-w25-lsr-doccell merge, PR #808 merge `6845d383f`; verdict SOUND 0c/0M/0m/1n)

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-LSR-REV-1 | n | `defect_n_w5sn_rev1_r014_cluster_census` is red at the review tip -- a FORM regression, not a truth regression: the pin's strict positional `loc_cell` (`row.split('|').nth(3)` -> u64) panics `InvalidDigit` on the `cap/` row (and `syscall/` would follow) because post-merge sanctioned integrator re-aims that kept both cells live-true re-wrote them comment-first (`95dfc054d` PR #809 corr-w25-ipc-pairing: syscall/ 12,343 -> 12,400; `8f4e9c906` PR #816 corr-w25-space-doors: cap/ 19,920 -> 20,639). At the merge `6845d383f` all four positionally-parsed cells (loader/component/cap/syscall) were bare and the pin was green on real literals (cap/ 19,920 == live, syscall/ 12,343 == live); the bare-cell contract this merge delivered survives on loader/ + component/ only. Doc values are live-true at tip -- the defect is form-vs-parser: restore the four-cell bare contract (comment moved after the number) or re-aim the w5sn parser to tolerate leading provenance comments. | docs/ring0/R0_14_TCB_STATEMENT.md `cap/` + `syscall/` rows (section-3 table); pin kernel/tests/r01a-host/src/r_rev_w5_sharedframe_nested.rs | corr lane pending | OPEN |

### rev-corr-ipc-doors findings (hostile re-verification of the corr-w25-ipc-doors merge, PR #810 merge `a4e1f78b8`; verdict SOUND 0c/0M/0m/0n)

Clean-records note: no new findings minted. Merge identity byte-clean -- two-parent shape (`6845d383f` integration / `a8db92cee` lane tip; merge-base `49c272388`), the tip->merge kernel/src delta EMPTY (scheduler.rs + endpoint.rs + notification.rs heals land byte-verbatim, P2 blob == M blob == TIP blob), every other delta a records union surface or disclosed integrator re-aim (32 files); junctions (.gitignore/TRACK-U/lib.rs) drop zero content lines and the ledger's only removals are four `| F-` rows re-resolved by the union (F-IT-REV-3/5 + F-ITA-REV-2 stamped MERGED by corr-w25-ipc-doors, F-LSR-1 stamped by corr-w25-lsr-doccell). All three heals re-derive REAL at merged tip `ec562162a`: F-IT-REV-3 `start_thread_inner` runs the `reply_thread.is_some()` consult between the Inactive/Suspended gate and the Ready mark (resume_thread_inner shape verbatim); F-IT-REV-5 `bound_pred_here` re-derives the tail-ward predecessor by inversion in endpoint.rs (send+recv) and notification.rs (pop_wait), zero `if!bound{break;` surviving; F-ITA-REV-2 the erased arm scans live neighbours (skipping its own index), falls back to head/tail cursors, re-verifies links before splice, decrements ready_count. Corr pin 9/9 + both rev pins' defect asserts green via real literals. Merge-time census re-measured exact (rows 1,223 / decls 1,437 / sites 1,442 / loc 173,804). New-defect sweep over the heal machinery: clean (lock-order hypotheses eliminated -- edition-2024 scrutinee drop; no caller holds a foreign THREADS guard; `_already_locked` variants bypass bound_pred_here). Review doc: `docs/tracku/REV_CORR_IPC_DOORS.md`. Evidence: `kernel/logs/rev-corr-ipc-doors/` + sidecar `kernel/logs/solo-integration/rev-corr-ipc-doors.cmd.txt`. Pin: `r_rev_corr_ipc_doors`.
