# Unsafe inventory

> **Hark Lane-C drift audit — recontado em `integration/native-alpha` @
> `c3073c126` (2026-10-23).** As alterações desta auditoria estão marcadas
> **[c3073c1]**. Contagem reproduzível com
> `python3 tools/hark-unsafe-count.py kernel/src /tmp/unsafe.json`
> (léxico = todas as ocorrências da palavra `unsafe`; "em código" = após
> remover comentários `//`, `/* */` e literais de string; blocos =
> `unsafe {`; contagem léxica ≠ blocos únicos ≠ segurança).
> Drift corrigido: os totais da baseline R0.0 (67 ficheiros / 426 / 114 /
> 47) estavam ~2× abaixo da realidade; todas as âncoras `ficheiro:linha`
> da tabela Critical/High tinham derivado; `UNSAFE-SYSCALL-001` apontava
> para `syscall/mod.rs:77-85`, que já não contém `unsafe` (a cópia de
> utilizador vive em `mm/usercopy.rs`); clusters novos (virtio net/rng,
> AMD-Vi, `vm.rs`, entrada `syscall`, `guest_console`) não estavam
> inventariados.
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Fornecer um inventário inicial auditável de operações unsafe e o método para expandir até cobertura integral.

## Estado e âmbito

**Partially implemented inventory.** ~~A contagem foi recalculada no checkout auditado: 67 ficheiros Rust em kernel/src, 426 ocorrências léxicas de unsafe, 114 de assembly/naked assembly e 47 allow(dead_code).~~ **[c3073c1]** 271 ficheiros Rust em `kernel/src` (60 com `unsafe` em código), **822** ocorrências léxicas de `unsafe` (**771** em código): **643** blocos `unsafe {`, **102** `unsafe fn` (incl. `unsafe extern "C" fn`), **3** `unsafe impl` (`entropy.rs`, `klog.rs`, `framebuffer.rs`), **20** atributos `#[unsafe(no_mangle|naked|link_section)]`; **145** invocações `asm!`/`naked_asm!`/`global_asm!`; **173** `allow(dead_code)`. Contagem lexical não equivale a blocos únicos nem a segurança.

## Contagem por cluster

Valores **[c3073c1]**: `unsafe` léxico (em código entre parênteses quando difere) / blocos / `unsafe fn` / asm. Coluna "R0.0" = valor anterior desta tabela.

| Cluster | unsafe [c3073c1] | blocos | fn | asm [c3073c1] | R0.0 unsafe/asm | Categoria | Evidência |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| VMX | 120 | 93 | 23 | 20 | 108 / 19 | Critical | arch/x86_64/vmx.rs |
| SVM | 60 | 52 | 8 | 9 | 47 / 7 | Critical | arch/x86_64/svm.rs |
| SMP | 72 | 61 | 8 | 11 | 29 / 6 | High | arch/x86_64/smp.rs |
| Syscall dispatcher | 30 | 29 | 0 | 0 | 25 / 0 | High | syscall/mod.rs |
| Syscall entry/CPU-local **[novo]** | 17 | 13 | 2 | 8 | — | High | arch/x86_64/syscall.rs |
| User copy **[novo — era UNSAFE-SYSCALL-001]** | 3 | 3 | 0 | 2 | — | High | mm/usercopy.rs |
| Scheduler | 40 (33) | 31 | 1 | 8 | 20 / 10 | High | sched/scheduler.rs |
| Context switch/FPU | 19 | 7 | 8 | 15 | 19 / 15 | High | arch/x86_64/context.rs |
| Interrupts | 21 | 21 | 0 | 11 | 15 / 9 | High | arch/x86_64/interrupts.rs |
| VMM | 23 | 21 | 2 | 6 | 13 / 4 | High | mm/vmm.rs |
| PMM | 12 | 9 | 2 | 0 | 10 / 0 | High | mm/pmm.rs |
| VT-d | 16 | 14 | 2 | 0 | 7 / 0 | High | iommu/intel_vtd.rs |
| AMD-Vi **[novo]** | 22 | 21 | 1 | 0 | — | High | iommu/amd_vi.rs |
| TLB | 29 (26) | 20 | 6 | 4 | 5 / 1 | High | mm/tlb.rs |
| VM object layer **[novo]** | 18 | 16 | 2 | 0 | — | High | vm.rs |
| Guest console bridge **[novo]** | 12 | 10 | 1 | 1 | — | High | guest_console.rs |
| virtio-net boot **[novo]** | 40 | 31 | 9 | 3 | — | Medium | virtio/net_boot.rs |
| virtio-rng boot **[novo]** | 18 | 12 | 6 | 0 | — | Medium | virtio/rng_boot.rs |
| ACPI/ELF/framebuffer/serial | 12 (10) / 8 (7) / 9 / 15 (13) | — | — | 0 / 0 / 3 / 5 | variável | Medium | acpi/, loader/elf.rs, framebuffer.rs, serial.rs |

### Contagem por módulo **[c3073c1: nova]**

| Módulo (`kernel/src/`) | ficheiros | `unsafe` léxico | em código | blocos `unsafe {` | `unsafe fn` | `unsafe impl` | `#[unsafe(..)]` | asm!/naked_asm!/global_asm! | allow(dead_code) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| arch/x86_64 | 27 | 376 | 375 | 300 | 59 | 0 | 15 | 96 | 12 |
| mm | 14 | 86 | 79 | 64 | 14 | 0 | 0 | 14 | 11 |
| virtio | 41 | 74 | 66 | 51 | 15 | 0 | 0 | 3 | 13 |
| syscall | 5 | 46 | 46 | 45 | 0 | 0 | 1 | 0 | 30 |
| iommu | 9 | 43 | 39 | 36 | 3 | 0 | 0 | 0 | 5 |
| sched | 8 | 41 | 34 | 32 | 1 | 0 | 1 | 9 | 1 |
| main.rs | 1 | 20 | 19 | 16 | 0 | 0 | 2 | 5 | 0 |
| vm.rs | 1 | 18 | 18 | 16 | 2 | 0 | 0 | 0 | 21 |
| serial.rs | 1 | 15 | 13 | 11 | 2 | 0 | 0 | 5 | 0 |
| guest_console.rs | 1 | 12 | 12 | 10 | 1 | 0 | 1 | 1 | 1 |
| loader | 2 | 12 | 11 | 11 | 0 | 0 | 0 | 0 | 0 |
| acpi | 9 | 12 | 10 | 9 | 1 | 0 | 0 | 0 | 0 |
| gcp_exec_mbox.rs | 1 | 10 | 10 | 10 | 0 | 0 | 0 | 0 | 1 |
| framebuffer.rs | 1 | 9 | 9 | 7 | 1 | 1 | 0 | 3 | 5 |
| irqmutex.rs | 1 | 5 | 5 | 5 | 0 | 0 | 0 | 4 | 0 |
| l04_stall_dump.rs | 1 | 6 | 5 | 3 | 2 | 0 | 0 | 2 | 0 |
| vm_doorbell.rs | 1 | 4 | 4 | 4 | 0 | 0 | 0 | 0 | 0 |
| entropy.rs | 1 | 3 | 3 | 2 | 0 | 1 | 0 | 0 | 0 |
| klog.rs | 1 | 3 | 3 | 2 | 0 | 1 | 0 | 0 | 0 |
| ipc | 5 | 2 | 2 | 2 | 0 | 0 | 0 | 0 | 2 |
| irq_probe.rs | 1 | 2 | 2 | 2 | 0 | 0 | 0 | 1 | 0 |
| panic.rs | 1 | 2 | 2 | 2 | 0 | 0 | 0 | 2 | 0 |
| pci | 4 | 2 | 2 | 2 | 0 | 0 | 0 | 0 | 0 |
| arch | 1 | 1 | 1 | 0 | 1 | 0 | 0 | 0 | 0 |
| cap | 8 | 5 | 1 | 1 | 0 | 0 | 0 | 0 | 16 |
| component | 58 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |
| dma_domain.rs | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |
| gcp_serial.rs | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |
| guest_control | 7 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 7 |
| object | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 11 |
| platform | 54 | 10 | 0 | 0 | 0 | 0 | 0 | 0 | 34 |
| stallwatch.rs | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| test.rs | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| **Total** | **271** | **822** | **771** | **643** | **102** | **3** | **20** | **145** | **173** |

A lista por ficheiro (60 ficheiros com `unsafe` em código) está no Apêndice A.

## Clusters Critical e High

| ID | Ficheiro/símbolo | Categoria | Operação | Pré-condições | Risco SMP | Cobertura | Estado |
| --- | --- | --- | --- | --- | --- | --- | --- |
| UNSAFE-VMX-001 | vmx.rs:3216 init_bsp_vmxon **[c3073c1: era :2310]** | Critical | VMXON/CR4/MSRs | BSP, CPUID, região alinhada | APs não suportados | build | por auditar |
| UNSAFE-VMX-002 | vmx.rs:4858 vmexit_stub (`unsafe extern "C" fn`) **[c3073c1: era :3199]** | Critical | frame asm/VMRESUME | layout e stack host | reentrância | build | por auditar |
| UNSAFE-SVM-001 | svm.rs:5785 enable_svme (fn segura; blocos `read_msr`/`write_msr` em :5786-5794) **[c3073c1: era :3483]** | Critical | EFER.SVME | AMD/SVM habilitado | estado BSP | histórico | por auditar |
| UNSAFE-SVM-002 | svm.rs:5822 svm_vmrun_stub **[c3073c1: era :3520]** | Critical | VMRUN/host save | VMCB/HSAVE válidos | vCPU única | histórico | por auditar |
| UNSAFE-SMP-001 | smp.rs:852 boot_aps (`cfg(not(r02b-i3ar2-linearizable))`) e smp.rs:1640 boot_aps (`cfg(r02b-i3ar2-linearizable)`) **[c3073c1: era :250; agora há duas variantes cfg]** | High | trampoline/IPI/MMIO | endereço físico fixo | todos os APs | nenhum | por auditar |
| UNSAFE-SMP-002 | smp.rs bootstrap payload | High | volatile trampoline payload | 0x8000 copied, serial BSP writer, Release/Acquire slot | AP late/alias | host layout/slot tests | I.2 |
| UNSAFE-SMP-003 | smp.rs I.3A deadline waits | High | ordered RDTSC / APIC IPI | validated invariant TSC and checked CPUID frequency before INIT | late AP / expiry | host clock tests, QEMU fallback | I.3A |
| UNSAFE-HPET-001 | pre_if_hpet.rs:598 read_u64_reg **[c3073c1: linha adicionada]** | Medium | volatile MMIO load | ACPI descriptor frozen; narrow map; offset ≤ 0xF8; 8-byte align; BSP pre-IF | none (no writes; no INIT) | host pure tests + KVM F.0 | F.0 |
| UNSAFE-HPET-002 | pre_if_hpet.rs:689 map_hpet_mmio invlpg | Medium | invlpg after map | pages just mapped at DIRECT_MAP+phys | BSP-only pre-SMP | mapping geometry host tests | F.0 |
| UNSAFE-PMT-001 | pre_if_pm_timer.rs:395 read_pm_io | Medium | `inl` 32-bit | FADT-validated SystemIO port; BSP pre-IF; never write | none | host models + KVM F.0W | F.0W |
| UNSAFE-PMT-002 | pre_if_pm_timer.rs:412 read_pm_mmio | Medium | volatile MMIO load | FADT SystemMemory map; NX/supervisor/UC; 4-byte | none | host + KVM | F.0W |
| UNSAFE-HPET-003 | pre_if_hpet.rs:615 write_u64_reg (0x10 only) | Medium | volatile MMIO store | F.0E transaction; ENABLE/RESTORE only; BSP pre-IF | none | host MMIO trace + KVM F.0E | F.0E |
| UNSAFE-PMT-003 | pre_if_pm_timer.rs:420 map_pm_mmio invlpg | Medium | invlpg after map | pages just mapped | BSP-only | geometry host tests | F.0W |
| UNSAFE-MM-001 | vmm.rs:293 table_at (`unsafe fn`) **[c3073c1: era :202]** | High | cast page-table | direct map válido | TLB/lifetime | build | por auditar |
| ~~UNSAFE-SYSCALL-001~~ | ~~syscall/mod.rs:77-85~~ **[c3073c1: obsoleto — essas linhas são `arm_ipc_timeout_from_frame`, sem `unsafe`; substituído por UNSAFE-UCOPY-001..003]** | High | user pointer copy | usercopy validado | processo morre | nenhum | substituído |
| UNSAFE-UCOPY-001 **[novo]** | mm/usercopy.rs:53-92 copy_from_user (`rep movsb` + janela de recuperação `gs:[16]/[96]/[104]`) | High | leitura de VA de utilizador como supervisor | `validate_user_window` (:43-44, walk USER em :242-285) **antes** da cópia; SMAP/SMEP não ativados (ver findings F-1) | validate→copy não atómico face a unmap/protect por thread irmã | nenhum teste negativo de corrida | por auditar |
| UNSAFE-UCOPY-002 **[novo]** | mm/usercopy.rs:114-151 copy_to_user | High | escrita em VA de utilizador como supervisor | `validate_user_window_write` (:104-105, USER+WRITABLE); CR0.WP não é forçado pelo kernel | idem | nenhum | por auditar |
| UNSAFE-UCOPY-003 **[novo]** | mm/usercopy.rs:220-223 copy_to_user_in_vspace (escrita via direct map em VSpace estrangeira) | High | `copy_nonoverlapping` para `phys+DIRECT_MAP_OFFSET` | `pin_vspace_walk` (:178) + `translate_user(...,true)` por página (:200) | o pin só bloqueia destroy (vmm.rs:1763), não unmap/reclaim da folha (findings F-2) | nenhum | por auditar |
| UNSAFE-SYSCALL-002 **[novo]** | syscall/mod.rs:114, 219, 244, 443, 3600, 3760, 3901, 4362 deref de `tcb.syscall_frame` (frame guardado de outra thread) | High | `*(syscall_frame as *const/*mut SyscallFrame)` | THREADS lock do peer + `syscall_frame != 0` + verificação de geração/estado | frame pertence a thread bloqueada noutro CPU | host tests de placement | por auditar |
| UNSAFE-IOMMU-001 | intel_vtd.rs:250 write_root_entry (`unsafe fn`) **[c3073c1: era :220]** | High | tabela DMA | ownership/domain | device concorrente | nenhum | por auditar |

## Método, limitações e atualização

Cada novo unsafe recebe ID, símbolo, pré-condições, aliases, interrupções, lifecycle e cobertura. Critical e High exigem teste negativo ou lacuna explicitamente aceite. Faltam contratos formais de aliasing, lock ordering e cleanup vCPU/IOMMU. Atualizar a contagem por leitura no checkout corrente; compilar não é prova de segurança.
### R0.2B-I.3A-F
HPET MMIO stores remain limited to General Configuration 0x10 via F.0E `f0e_restore_once` / enable path. Calibration consumer performs only volatile HPET counter reads and `lfence;rdtsc`.

I.3A-F is CLOSED; its HPET/PM Timer ownership boundary is unchanged. The
not-started R0.2B-I.LD handoff may alter only the legacy BSP observation of
already-published AP state. It must add no MMIO, timer, IRQ, scheduler, slot,
epoch, INIT/SIPI, or TLB unsafe surface.

## Apêndice A — ficheiros com `unsafe` em código **[c3073c1]**

Gerado por `tools/hark-unsafe-count.py` em `c3073c126`; caminhos relativos a `kernel/src/`.

| Ficheiro | em código | blocos | `unsafe fn` | asm |
|---|---:|---:|---:|---:|
| arch/x86_64/vmx.rs | 120 | 93 | 23 | 20 |
| arch/x86_64/smp.rs | 72 | 61 | 8 | 11 |
| arch/x86_64/svm.rs | 60 | 52 | 8 | 9 |
| virtio/net_boot.rs | 40 | 31 | 9 | 3 |
| sched/scheduler.rs | 33 | 31 | 1 | 8 |
| syscall/mod.rs | 30 | 29 | 0 | 0 |
| mm/tlb.rs | 26 | 20 | 6 | 4 |
| mm/vmm.rs | 23 | 21 | 2 | 6 |
| iommu/amd_vi.rs | 22 | 21 | 1 | 0 |
| arch/x86_64/interrupts.rs | 21 | 21 | 0 | 11 |
| arch/x86_64/context.rs | 19 | 7 | 8 | 15 |
| main.rs | 19 | 16 | 0 | 5 |
| virtio/rng_boot.rs | 18 | 12 | 6 | 0 |
| vm.rs | 18 | 16 | 2 | 0 |
| arch/x86_64/syscall.rs | 17 | 13 | 2 | 8 |
| iommu/intel_vtd.rs | 16 | 14 | 2 | 0 |
| serial.rs | 13 | 11 | 2 | 5 |
| arch/x86_64/mod.rs | 12 | 11 | 1 | 5 |
| guest_console.rs | 12 | 10 | 1 | 1 |
| mm/pmm.rs | 12 | 9 | 2 | 0 |
| syscall/telemetry.rs | 12 | 12 | 0 | 0 |
| mm/exhaustion_probe.rs | 11 | 9 | 2 | 0 |
| arch/x86_64/idt.rs | 10 | 7 | 0 | 4 |
| gcp_exec_mbox.rs | 10 | 10 | 0 | 0 |
| framebuffer.rs | 9 | 7 | 1 | 3 |
| arch/x86_64/ioapic.rs | 8 | 6 | 2 | 0 |
| arch/x86_64/pit_accum.rs | 7 | 4 | 3 | 2 |
| loader/elf.rs | 7 | 7 | 0 | 0 |
| virtio/transport.rs | 7 | 7 | 0 | 0 |
| arch/x86_64/pre_if_hpet.rs | 6 | 6 | 0 | 2 |
| arch/x86_64/tss.rs | 5 | 5 | 0 | 0 |
| irqmutex.rs | 5 | 5 | 0 | 4 |
| l04_stall_dump.rs | 5 | 3 | 2 | 2 |
| acpi/rsdp.rs | 4 | 4 | 0 | 0 |
| arch/x86_64/bootstrap_slot.rs | 4 | 2 | 2 | 0 |
| arch/x86_64/timer.rs | 4 | 3 | 1 | 1 |
| loader/mod.rs | 4 | 4 | 0 | 0 |
| syscall/helpers.rs | 4 | 4 | 0 | 0 |
| vm_doorbell.rs | 4 | 4 | 0 | 0 |
| acpi/sdt.rs | 3 | 3 | 0 | 0 |
| arch/x86_64/bootstrap_deadline.rs | 3 | 3 | 0 | 1 |
| arch/x86_64/pic.rs | 3 | 2 | 1 | 1 |
| arch/x86_64/pre_if_pm_timer.rs | 3 | 3 | 0 | 2 |
| entropy.rs | 3 | 2 | 0 | 0 |
| klog.rs | 3 | 2 | 0 | 0 |
| mm/usercopy.rs | 3 | 3 | 0 | 2 |
| acpi/mod.rs | 2 | 1 | 1 | 0 |
| ipc/endpoint.rs | 2 | 2 | 0 | 0 |
| irq_probe.rs | 2 | 2 | 0 | 1 |
| mm/frame.rs | 2 | 0 | 2 | 0 |
| mm/mod.rs | 2 | 2 | 0 | 2 |
| panic.rs | 2 | 2 | 0 | 2 |
| pci/ecam.rs | 2 | 2 | 0 | 0 |
| acpi/madt.rs | 1 | 1 | 0 | 0 |
| arch/mod.rs | 1 | 0 | 1 | 0 |
| arch/x86_64/gdt.rs | 1 | 1 | 0 | 4 |
| cap/space.rs | 1 | 1 | 0 | 0 |
| iommu/mod.rs | 1 | 1 | 0 | 0 |
| sched/mod.rs | 1 | 1 | 0 | 1 |
| virtio/boot_selftest.rs | 1 | 1 | 0 | 0 |
