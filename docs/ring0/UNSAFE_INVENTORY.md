# Unsafe inventory
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Fornecer um inventário inicial auditável de operações unsafe e o método para expandir até cobertura integral.

## Estado e âmbito

**Partially implemented inventory.** A contagem foi recalculada no checkout auditado: 67 ficheiros Rust em kernel/src, 426 ocorrências léxicas de unsafe, 114 de assembly/naked assembly e 47 allow(dead_code). Contagem lexical não equivale a blocos únicos nem a segurança.

## Contagem por cluster

| Cluster | unsafe | asm | Categoria | Evidência |
| --- | ---: | ---: | --- | --- |
| VMX | 82 | 17 | Critical | kernel/src/arch/x86_64/vmx.rs |
| SVM | 40 | 6 | Critical | kernel/src/arch/x86_64/svm.rs |
| SMP | 29 | 6 | High | arch/x86_64/smp.rs |
| Syscall dispatcher | 25 | 0 | High | syscall/mod.rs |
| Scheduler | 20 | 10 | High | sched/scheduler.rs |
| Context switch/FPU | 19 | 15 | High | arch/x86_64/context.rs |
| Interrupts | 15 | 9 | High | arch/x86_64/interrupts.rs |
| VMM | 13 | 4 | High | mm/vmm.rs |
| PMM | 10 | 0 | High | mm/pmm.rs |
| VT-d | 7 | 0 | High | iommu/intel_vtd.rs |
| TLB | 5 | 1 | High | mm/tlb.rs |
| ACPI/ELF/framebuffer/serial | variável | variável | Medium | módulos respetivos |

## Clusters Critical e High

| ID | Ficheiro/símbolo | Categoria | Operação | Pré-condições | Risco SMP | Cobertura | Estado |
| --- | --- | --- | --- | --- | --- | --- | --- |
| UNSAFE-VMX-001 | vmx.rs:890 init_bsp_vmxon | Critical | VMXON/CR4/MSRs | BSP, CPUID, região alinhada | APs não suportados | build | por auditar |
| UNSAFE-VMX-002 | vmx.rs:1163 vmexit_stub | Critical | frame asm/VMRESUME | layout e stack host | reentrância | build | por auditar |
| UNSAFE-SVM-001 | svm.rs:1318 enable_svme | Critical | EFER.SVME | AMD/SVM habilitado | estado BSP | histórico | por auditar |
| UNSAFE-SVM-002 | svm.rs:1359 svm_vmrun_stub | Critical | VMRUN/host save | VMCB/HSAVE válidos | vCPU única | histórico | por auditar |
| UNSAFE-SMP-001 | smp.rs:250 boot_aps | High | trampoline/IPI/MMIO | endereço físico fixo | todos os APs | nenhum | por auditar |
| UNSAFE-SMP-002 | smp.rs bootstrap payload | High | volatile trampoline payload | 0x8000 copied, serial BSP writer, Release/Acquire slot | AP late/alias | host layout/slot tests | I.2 |
| UNSAFE-SMP-003 | smp.rs I.3A deadline waits | High | ordered RDTSC / APIC IPI | validated invariant TSC and checked CPUID frequency before INIT | late AP / expiry | host clock tests, QEMU fallback | I.3A |
| UNSAFE-HPET-001 | pre_if_hpet.rs read_u64_reg | Medium | volatile MMIO load | ACPI descriptor frozen; narrow map; offset ≤ 0xF8; 8-byte align; BSP pre-IF | none (no writes; no INIT) | host pure tests + KVM F.0 | F.0 |
| UNSAFE-HPET-002 | pre_if_hpet.rs map_hpet_mmio invlpg | Medium | invlpg after map | pages just mapped at DIRECT_MAP+phys | BSP-only pre-SMP | mapping geometry host tests | F.0 |
| UNSAFE-PMT-001 | pre_if_pm_timer.rs read_pm_io | Medium | `inl` 32-bit | FADT-validated SystemIO port; BSP pre-IF; never write | none | host models + KVM F.0W | F.0W |
| UNSAFE-PMT-002 | pre_if_pm_timer.rs read_pm_mmio | Medium | volatile MMIO load | FADT SystemMemory map; NX/supervisor/UC; 4-byte | none | host + KVM | F.0W |
| UNSAFE-HPET-003 | pre_if_hpet.rs write_u64_reg (0x10 only) | Medium | volatile MMIO store | F.0E transaction; ENABLE/RESTORE only; BSP pre-IF | none | host MMIO trace + KVM F.0E | F.0E |
| UNSAFE-PMT-003 | pre_if_pm_timer.rs map_pm_mmio invlpg | Medium | invlpg after map | pages just mapped | BSP-only | geometry host tests | F.0W |
| UNSAFE-MM-001 | vmm.rs:202 table_at | High | cast page-table | direct map válido | TLB/lifetime | build | por auditar |
| UNSAFE-SYSCALL-001 | syscall/mod.rs:77-85 | High | user pointer copy | usercopy validado | processo morre | nenhum | por auditar |
| UNSAFE-IOMMU-001 | intel_vtd.rs:220 write_root_entry | High | tabela DMA | ownership/domain | device concorrente | nenhum | por auditar |

## R0.1F thread-lifetime additions (2026-10-23)

| ID | Ficheiro/símbolo | Categoria | Operação | Pré-condições | Risco SMP | Cobertura |
| --- | --- | --- | --- | --- | --- | --- |
| UNSAFE-SCHED-001 | `arch/x86_64/syscall.rs` `complete_fastpath_switch` call in `syscall_entry` | High | call Rust after CR3/RSP switch on incoming kernel stack | target frame at `gs:[88]`, FASTPATH_SWITCH set by the same CPU, IF=0 | outgoing completion record is per-CPU and identity/epoch bound; SMP runtime unproven | QEMU TCG A3 cycle; host lifetime model |
| UNSAFE-MM-002 | `mm/pmm.rs` `is_free_frame` | High | bounded free-list traversal through the direct map | allocator initialized; scan bounded by `total_frames`; read-only | teardown path only, PMM lock held | PMM host suite + A1/A3 conservation |
| UNSAFE-MM-003 | `mm/vmm.rs` `validate_user_half` / `destroy_vspace_inner` | High | direct-map page-table walk and free | `CREATED_VSPACES` claim, no active/pending CR3, no live TCB users, huge leaves prevalidated | registry claim prevents concurrent free; SMP runtime unproven | A1 self-test + A3 QEMU + host lifetime |

## Método, limitações e atualização

Cada novo unsafe recebe ID, símbolo, pré-condições, aliases, interrupções, lifecycle e cobertura. Critical e High exigem teste negativo ou lacuna explicitamente aceite. Faltam contratos formais de aliasing, lock ordering e cleanup vCPU/IOMMU. Atualizar a contagem por leitura no checkout corrente; compilar não é prova de segurança.
### R0.2B-I.3A-F
HPET MMIO stores remain limited to General Configuration 0x10 via F.0E `f0e_restore_once` / enable path. Calibration consumer performs only volatile HPET counter reads and `lfence;rdtsc`.

I.3A-F is CLOSED; its HPET/PM Timer ownership boundary is unchanged. The
not-started R0.2B-I.LD handoff may alter only the legacy BSP observation of
already-published AP state. It must add no MMIO, timer, IRQ, scheduler, slot,
epoch, INIT/SIPI, or TLB unsafe surface.

### 39.4 removal refresh (2026-09-22)

Recontagem lexical (`unsafe fn` + `unsafe {`) após a remoção do conjunto
Phase-7 do Ring 0: VMX 108→82, asm 19→17; SVM 53→40 (a contagem 47 da
linha-base era anterior à recontagem — o valor auditado no checkout era 53),
asm 7→6. UNSAFE-VMX-002 (vmexit_stub) e UNSAFE-SVM-001/002 (enable_svme,
svm_vmrun_stub) permanecem — mecanismo kept per P39-R2; as linhas dos IDs
foram re-ancoradas ao checkout pós-remoção.

### 42.6 refresh row (2026-09-23, PLAN-PHASE42 42.6 — re-derived at HEAD `9495733d`)

Lexical recount under the declared convention (`unsafe fn` + `unsafe {`
+ `unsafe impl` per line; `asm!` per line — the 42.2 TCB statement's
convention verbatim):

```
find kernel/src -name '*.rs' | wc -l                                  -> 248
cat $(find kernel/src -name '*.rs') | wc -l                           -> 140,584
rg -c 'unsafe fn|unsafe \{|unsafe impl' kernel/src -g '*.rs' | sum    -> 556 (47 files)
rg -c 'asm!' kernel/src -g '*.rs' | sum                               -> 132
```

Identical to the 42.2 TCB statement — zero delta this phase (doc+H
only; the merges since 42.2's HEAD touched docs, tools, and userland
lanes, never `kernel/src`). Cluster anchors re-verified: VMX 82
unsafe / 17 `asm!` @ 1,608 lines, SVM 40 / 6 @ 1,602, smp.rs 58 / 10,
ioapic.rs 5 / 0. The baseline-era cluster table above stays
era-recorded; the Critical/High ID rows' anchors stand unchanged.

### a-i1-corr recount row (2026-09-23 — re-derived post-a-i1-corr)

Lexical recount under the declared convention:

```
find kernel/src -name '*.rs' | wc -l                                  -> 248
cat $(find kernel/src -name '*.rs') | wc -l                           -> 140,636
rg -c 'unsafe fn|unsafe \{|unsafe impl' kernel/src -g '*.rs' | sum    -> 556 (47 files)
rg -c 'asm!' kernel/src -g '*.rs' | sum                               -> 132
```

+52 LoC vs the 42.6 row — the a-i1-corr kernel/src delta
(`cap/space.rs` +27, `sched/scheduler.rs` +10, `syscall/mod.rs` +15);
no `unsafe`/`asm!` delta.

### i1-corr2 recount row (2026-09-23 — re-derived post-i1-corr2)

Lexical recount under the declared convention:

```
find kernel/src -name '*.rs' | wc -l                                  -> 248
cat $(find kernel/src -name '*.rs') | wc -l                           -> 140,679
rg -c 'unsafe fn|unsafe \{|unsafe impl' kernel/src -g '*.rs' | sum    -> 556 (47 files)
rg -c 'asm!' kernel/src -g '*.rs' | sum                               -> 132
```

+43 LoC vs the a-i1-corr row — the i1-corr2 kernel/src delta
(`sched/scheduler.rs` +35, `syscall/mod.rs` +8; the i-rev-1
corrective's `was_dying || pending_exit_recorded` conditional
restore, pending-exit release on erase, the pending-record reader,
and in-hold tid re-verify); no `unsafe`/`asm!` delta.

### i2-corr recount row (2026-09-23 — re-derived post-i2-corr)

Lexical recount under the declared convention:

```
find kernel/src -name '*.rs' | wc -l                                  -> 248
cat $(find kernel/src -name '*.rs') | wc -l                           -> 140,766
rg -c 'unsafe fn|unsafe \{|unsafe impl' kernel/src -g '*.rs' | sum    -> 556 (47 files)
rg -c 'asm!' kernel/src -g '*.rs' | sum                               -> 132
```

+48 LoC vs the i1-corr2 row — the i2-corr kernel/src delta
(`sched/scheduler.rs` +41, `syscall/mod.rs` +7; the i-rev-2
corrective's committed-flag discipline —
`mark_dying_commit_pending_exit` (mark + `committed` flip under one
THREADS hold), the `pending_exit_committed` reader, the
`(idx, vspace, committed)` triple rows); no `unsafe`/`asm!` delta.

### a-cap-corr recount row (2026-09-23 — re-derived post-a-cap-corr)

Lexical recount under the declared convention:

```
find kernel/src -name '*.rs' | wc -l                                  -> 248
cat $(find kernel/src -name '*.rs') | wc -l                           -> 140,860
rg -c 'unsafe fn|unsafe \{|unsafe impl' kernel/src -g '*.rs' | sum    -> 556 (47 files)
rg -c 'asm!' kernel/src -g '*.rs' | sum                               -> 132
```

+94 LoC vs the i2-corr row — the a-cap-corr kernel/src delta
(`cap/space.rs` +60, `syscall/helpers.rs` +31, `cap/untyped.rs` +3;
the audit-cap-1 corrective's owner-or-REVOKE share gate on both
gmem doors, the per-type `narrow_reply_caps` mask, and the notes
sweep); no `unsafe`/`asm!` delta.

## a-sch-corr recount row (2026-09-23 — re-derived post-a-sch-corr)

```
find kernel/src -name '*.rs' | wc -l                                  -> 248
cat $(find kernel/src -name '*.rs') | wc -l                           -> 141,373
rg -c 'unsafe fn|unsafe \{|unsafe impl' kernel/src -g '*.rs' | sum    -> 556 (47 files)
rg -c 'asm!' kernel/src -g '*.rs' | sum                               -> 132
```

+513 LoC vs the a-cap-corr row — the a-sch-corr kernel/src delta
(`ipc/endpoint.rs` +189, `sched/scheduler.rs` +116, `cap/space.rs` +95,
`ipc/notification.rs` +63, `sched/tcb.rs` +31, `syscall/mod.rs` +12,
`syscall/abi.rs` +7; the audit-sched-1 corrective's recorded-insert-level
reprio fix, identity-bound wait links + stale-link delivery refusal,
deadline-disarm/cancel-arm/sentinel/`push_*_front` dispositions); no
`unsafe`/`asm!` delta.


### a-sch-corr-merge recount row (2026-09-23 — re-derived post-merge)

The a-sch-corr lane's own figure (141,373) carried +137 by the
cap-r1-corr merge (`9bd07e0d`: `cap/space.rs` +186, `syscall/helpers.rs`
−55, `syscall/mod.rs` +6 — the reply-narrowing moved into the deposit +
`free_frame_object` mirrored): **248 .rs / 141,510 LoC / 556 lexical
unsafe / 132 `asm!`** re-derived under the stated convention. No
`unsafe`/`asm!` delta.


### a-mem-corr-merge recount row (2026-09-23 — re-derived post-merge)

The a-mem-corr lane's own figure (141,233) carried +650 by the
U15-merge + a-sch-corr-merge tails (the cap-r1-corr +137 and
a-sch-corr +513 hops): **248 .rs / 141,883 LoC / 557 lexical
unsafe / 132 `asm!`** re-derived under the stated convention. The
lane's delta (`mm/` +231: `vmm.rs` +158, `usercopy.rs` +38,
`pmm.rs` +19, `mod.rs` +10, `address.rs` +6; `syscall/` +116:
`mod.rs` +108, `helpers.rs` +8; `cap/space.rs` +11;
`component/consumer.rs` +8; `loader/mod.rs` +7 — the audit-mem-1
corrective's stored-root door gates + `unmap_page_expect`, the
leaf-flagged direct-map copy, `DetectorOffline`, the
tombstone-first destroy, the spawn-time + roottask VSpace
registrations, the running-root exemptions) carries the first
recount-row unsafe delta: +1 (`unmap_page_expect`'s `unsafe {}`
walk block; mm 61→62). No `asm!` delta.


### sch-r1-corr recount row (2026-09-23 — re-derived post-sch-r1-corr)

```
find kernel/src -name '*.rs' | wc -l                                  -> 248
cat $(find kernel/src -name '*.rs') | wc -l                           -> 142,179
rg -c 'unsafe fn|unsafe \{|unsafe impl' kernel/src -g '*.rs' | sum    -> 557 (47 files)
rg -c 'asm!' kernel/src -g '*.rs' | sum                               -> 132
```

+296 LoC vs the a-mem-corr-merge row — the sch-r1-corr kernel/src
delta (`ipc/endpoint.rs` +147, `ipc/notification.rs` +69,
`sched/scheduler.rs` +33, `arch/x86_64/interrupts.rs` +23,
`sched/tcb.rs` +11, `cap/space.rs` +11, `sched/mod.rs` +2; the
sch-rev-1 corrective's append-side cursor identity gates +
refuse-and-scan anchors, pi-order skip-not-stop, fault-forward
commit routing, committed-state cancel gates, and the
wait-instance `ipc_block_seq` purge tuples); no `unsafe`/`asm!`
delta.

### a-virt-corr recount row (2026-09-23 — re-derived post-a-virt-corr)

Re-derived under the stated convention: **248 .rs / 142,250 LoC / 557
lexical unsafe / 132 `asm!`** — +367 LoC vs the a-mem-corr-merge
figure, the a-virt-corr kernel/src delta (`syscall/` +124:
`mod.rs` +124 — the check→translate→arm SETUP_QUEUE rewrite +
per-door `bar_len` plumbing + the SET_STATUS FEATURES_OK echo leg +
the latch-after-verdict reorder; `iommu/` +47: `mod.rs` +47 —
`verify_iova_translation` + the quad probe tuple; `virtio/` +196:
`transport.rs` +63, `handoff.rs` +58, `queue/packed/chain.rs` +60,
`queue/ring.rs` +7, `queue/chain.rs` +4, `boot_selftest.rs` +4,
`mod.rs` ±0 — the
grant-bound `checked_mmio_addr`, `validate_caps_against_grant`,
per-position wrap marks, indirect `check_metadata`, the heapsort
sweep, `cap_len` honoring + `MissingNotifyCfg`). No `unsafe`/`asm!`
delta.

## Recount — a-virt-corr merge (`corr/virt-1`)

Re-derived under the stated convention after merging `corr/virt-1`:
**248 .rs / 142,546 LoC / 557 lexical unsafe / 132 `asm!`** — +663 LoC
vs the a-mem-corr-merge figure (the sch-r1-corr +296 and a-virt-corr
+367 deltas); unsafe and `asm!` unchanged.


### mem-r1-corr recount row (2026-09-23 — re-derived post-mem-r1-corr)

Lexical recount under the declared convention:

```
find kernel/src -name '*.rs' | wc -l                                  -> 248
cat $(find kernel/src -name '*.rs') | wc -l                           -> 142,408
rg -c 'unsafe fn|unsafe \{|unsafe impl' kernel/src -g '*.rs' | sum    -> 557 (47 files)
rg -c 'asm!' kernel/src -g '*.rs' | sum                               -> 132
```

+497 LoC vs the a-mem-corr-merge row — the mem-r1-corr kernel/src
delta (`mm/` +231: `vmm.rs` +166, `pmm.rs` +62, `usercopy.rs` +3;
`syscall/` +93: `mod.rs` +65, `helpers.rs` +28; `arch/` +90:
`vmx.rs` +48, `svm.rs` +42; `sched/` +45: `scheduler.rs` +35,
`tcb.rs` +10; `cap/space.rs` +20; `component/consumer.rs` +15;
`loader/mod.rs` +3; the mem-rev-1 corrective's VSpace
incarnation/generation plumbing — `(root, generation)` records,
one-way tombstones, generation-exact doors, bound-TCB grants — the
CAP_SPACE-held consult+walk doors, the DetectorOffline parked-free
degrade, and the honored frees). No `unsafe`/`asm!` delta.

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

### virt-r1-corr recount row (2026-09-23 — re-derived post-virt-r1-corr)

Lexical recount under the declared convention:

```
find kernel/src -name '*.rs' | wc -l                                  -> 248
cat $(find kernel/src -name '*.rs') | wc -l                           -> 143,233
rg -c 'unsafe fn|unsafe \{|unsafe impl' kernel/src -g '*.rs' | sum    -> 557 (47 files)
rg -c 'asm!' kernel/src -g '*.rs' | sum                               -> 132
```

+162 LoC vs the mem-r1-corr-merge row — the virt-r1-corr kernel/src
delta (`syscall/` +132: `mod.rs` +132 — the SETUP_QUEUE CAP_SPACE
umbrella, the armed-record retire on the three post-enable unwind
legs, the different-queue arm refusal, the NOTIFY armed-record gate,
and the typed `!pci-program`/`common_cfg`-absent refusals across the
five doors; `iommu/` +27: `mod.rs` +27 — the per-IOVA extent walk +
the F-VIRT-REV-1-8 narrowness note; `virtio/` +3:
`boot_selftest.rs` +3 — the claim grant's honest tail). No
`unsafe`/`asm!` delta.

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

### a-ulib-corr recount row (2026-09-23 — re-derived post-a-ulib-corr-merge)

Lexical recount under the declared convention at the merge tree:

```
find kernel/src -name '*.rs' | wc -l                                  -> 248
cat $(find kernel/src -name '*.rs') | wc -l                           -> 143,970
rg -c 'unsafe fn|unsafe \{|unsafe impl' kernel/src -g '*.rs' | sum    -> 560 (48 files)
rg -c 'asm!' kernel/src -g '*.rs' | sum                               -> 133
```

+245 LoC net over the a-boot-corr-merge row (the lane cut pre-boot-merge
at 143,622/559 — merged truth recomputed mechanically) — the a-ulib-corr kernel/src
delta (`syscall/` +245: `mod.rs` +245 — the F-ULIB-1-1
badge-provenance arms: `ipc_badge`-stamped pending installs and the
delivered-`badge` rdi writes on every arm, the two former rax-only
arms grown into full `write_recv_output` copyouts (F-ULIB-1-2), the
chained-block wake's pending consume (F-ULIB-1-3), and the reply
leg's deliverable-count narrowing + r14 struct report
(F-ULIB-1-4)). +1 unsafe — the reply-leg plan closure's
`unsafe {}` frame read (`syscall/` 47→48); no `asm!` delta.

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
and `asm!` unchanged.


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
endpoint-gone leg retire — `mod` 37→35); `asm!` unchanged.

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
unchanged.


## a-ipc-corr recount row (2026-09-23 — re-derived post-a-ipc-corr)

Re-derived under the stated convention at the merged tree:
**248 .rs / 144,751 LoC / 559 lexical unsafe / 133 `asm!`** — +421
LoC net, +1 unsafe over the a-sys-corr figure (the lane's own-tree
row was 144,512/561 vs its pre-sys-merge cut — merge-chronology
renumbered); the a-ipc-corr kernel/src
delta (`syscall/` +180 merged: `mod` +180 net — the
F-IPC-1-2 `pending_send_error` consume on all eight SYS_CALL
resume legs + the F-IPC-1-11 non-CALL reply refuse with the
door's `unsafe {}` frame reads inside the gen+state hold (the +1
unsafe — `mod` 35→36) + the F-IPC-1-12 migrating-client
`push_send_front` restore, net over the a-sys-corr arms it
overlays; `arch/` +94: `x86_64/syscall` +82 — the F-IPC-1-3/-1-4/-1-6
fastpath chained-arm semantics (sender-badge delivery, is_call
reply-pairing, cap-carrying refuse, `reply_thread` revalidation)
+ the F-IPC-1-5 delivery clears, `x86_64/interrupts` +12 — the
F-IPC-1-7 queued fault-forward unlink + the F-IPC-1-13 badge
provenance doc; `sched/` +86: `scheduler` +86 — the F-IPC-1-1
suspend-window refusal + post-hold unlink + `fault_reply_thread`
field-clear parity + the F-IPC-1-8/-1-10 cancel-flag clears;
`ipc/` +61: `endpoint` +45 + `notification` +16 — the F-IPC-1-9
gated head advances + the Suspended/cancelled waiter refusals);
`asm!` unchanged.


## ipc-r1-corr recount row (2026-09-23 — re-derived post-ipc-r1-corr)

Re-derived under the stated convention at the lane tree:
**248 .rs / 144,763 LoC / 559 lexical unsafe / 133 `asm!`** — +12
LoC net, +0 unsafe over the a-ipc-corr figure; the ipc-r1-corr
kernel/src delta is `arch/x86_64/syscall` +12 (the F-IPC-REV-1-1
fastpath chained-pick `gen + state == BlockedOnSend` revalidation
— a safe-code `.filter` arm beside the existing callsite, mirroring
the slowpath's mod.rs:4189 gate — plus its bound comment); `asm!`
unchanged.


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
