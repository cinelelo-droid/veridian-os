# Unsafe inventory
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Fornecer um inventário inicial auditável de operações unsafe e o método para expandir até cobertura integral.

## Estado e âmbito

**Partially implemented inventory.** A contagem foi recalculada no checkout auditado: 67 ficheiros Rust em kernel/src, 426 ocorrências léxicas de unsafe, 114 de assembly/naked assembly e 47 allow(dead_code). Contagem lexical não equivale a blocos únicos nem a segurança.

## Contagem por cluster

| Cluster | unsafe | asm | Categoria | Evidência |
| --- | ---: | ---: | --- | --- |
| VMX | 108 | 19 | Critical | kernel/src/arch/x86_64/vmx.rs |
| SVM | 47 | 7 | Critical | kernel/src/arch/x86_64/svm.rs |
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
| UNSAFE-VMX-001 | vmx.rs:2310 init_bsp_vmxon | Critical | VMXON/CR4/MSRs | BSP, CPUID, região alinhada | APs não suportados | build | por auditar |
| UNSAFE-VMX-002 | vmx.rs:3199 vmexit_stub | Critical | frame asm/VMRESUME | layout e stack host | reentrância | build | por auditar |
| UNSAFE-SVM-001 | svm.rs:3483 enable_svme | Critical | EFER.SVME | AMD/SVM habilitado | estado BSP | histórico | por auditar |
| UNSAFE-SVM-002 | svm.rs:3520 svm_vmrun_stub | Critical | VMRUN/host save | VMCB/HSAVE válidos | vCPU única | histórico | por auditar |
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
| UNSAFE-SYSCALL-001 | syscall/mod.rs (dispatch entry / usercopy recovery) | High | user pointer copy | usercopy validado; recovery frame exclusivo por CPU (V-001) | processo morre | host 187 + runtime audit tests | RESOLVED |
| UNSAFE-IOMMU-001 | intel_vtd.rs:220 write_root_entry | High | tabela DMA | ownership/domain | device concorrente | nenhum | por auditar |

## Método, limitações e atualização

Cada novo unsafe recebe ID, símbolo, pré-condições, aliases, interrupções, lifecycle e cobertura. Critical e High exigem teste negativo ou lacuna explicitamente aceite. Faltam contratos formais de aliasing, lock ordering e cleanup vCPU/IOMMU. Atualizar a contagem por leitura no checkout corrente; compilar não é prova de segurança.
### R0.2B-I.3A-F
HPET MMIO stores remain limited to General Configuration 0x10 via F.0E `f0e_restore_once` / enable path. Calibration consumer performs only volatile HPET counter reads and `lfence;rdtsc`.

I.3A-F is CLOSED; its HPET/PM Timer ownership boundary is unchanged. The
not-started R0.2B-I.LD handoff may alter only the legacy BSP observation of
already-published AP state. It must add no MMIO, timer, IRQ, scheduler, slot,
epoch, INIT/SIPI, or TLB unsafe surface.

## UNSAFE-SYSCALL-001 — RESOLVED

UNSAFE-SYSCALL-001 covered the raw user-pointer copy and its fault-recovery
path in the syscall dispatcher. It is now RESOLVED by the V-001/V-002/V-003
patch:

- **V-001**: the interrupt dispatch boundary now hands the frame to Rust as
  `*mut InterruptFrame`, converted to `&mut` exactly once (`idt.rs`
  `interrupt_dispatch`). The `#GP`/`#PF` usercopy-recovery handlers assign
  `frame.rip` directly instead of casting `&InterruptFrame` to `*mut` and
  dereferencing it, removing the aliasing UB in the recovery path. Grep
  proof: `rg "as \*const InterruptFrame as \*mut"` returns nothing.
- **V-002**: a stored `syscall_frame` pointer is dereferenced only under the
  owning TCB lock with INV-013 generation equality verified, eliminating the
  stale-frame dereference class.
- **V-003**: the result handoff slot (`frame.rax`) is now Release-stored by
  wake paths and Acquire-loaded by resuming threads via
  `AtomicU64::from_ptr`, making the result handoff formally synchronized.

Establishing sites: `kernel/src/arch/x86_64/idt.rs` (interrupt_dispatch),
`kernel/src/arch/x86_64/interrupts.rs` (`general_protection_handler`,
`page_fault_handler`), `kernel/src/arch/x86_64/syscall.rs`
(`try_fastpath_lookup`), `kernel/src/syscall/mod.rs` (`dispatch`, helper
`load_syscall_result`/`store_syscall_result`).
