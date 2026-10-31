# PLAN.md — Hardening Agente A (Núcleo do Kernel)

Data: 2026-09-01
Worktree: C:/Users/leo1l/veridian-hardening-A-wt
Branch: hardening-A (from phase5-reconciled @ 09b9c91)

## Objetivo

Penteia-fina no núcleo do kernel VeridianOS (escopo A), procurando
bugs, falhas de segurança/memory-safety, dívida técnica, inconsistências
e oportunidades de robustez. Cada bug confirmado é corrigido com teste
que o prove, commit atómico, re-verificação completa.

## Escopo (exclusivo)

- kernel/src/arch/        (x86_64: context, gdt, idt, interrupts, smp,
                           syscall, vmx, svm, hypervisor, pre_if_hpet,
                           ioapic, pic, timer, tsc_hpet_calibration, tss)
- kernel/src/acpi/        (madt, hpet, fadt, dmar, ivrs, mcfg, rsdp, sdt)
- kernel/src/mm/          (address, pmm, vmm, frame, tlb*, usercopy, user_range)
- kernel/src/sched/       (scheduler, sc, tcb, placement)
- kernel/src/loader/      (elf)
- kernel/src/cap/         (capability, space, cnode, cdt, untyped, transfer_policy)
- kernel/src/main.rs
- shared/                 (boot_info, g3_contract, syscall_abi)
- bootloader/             (main, paging)

Fora do escopo (Agente B): platform, virtio, iommu, syscall dispatcher,
object, component, guest_control, crates, tests, tools. Problemas
cross-boundary são registados e reportados, NÃO resolvidos.

## Método (ciclo iterativo, por ficheiro)

FASE 1 VÊ → FASE 2 VERIFICA (teste que falha) → FASE 3 CORRIGE →
FASE 4 REVERIFICA (cargo check + bateria + fuzz) → FASE 5 REPORTA.

Regras de higiene R-H1..R-H10 em rigor. Commits atómicos um-finding-um-commit.
Ledger append-only em kernel/docs/hardening/FINDINGS-A.md.

## Ordem de ataque (por prioridade de severidade)

### Passo 1 — cap/ (segurança crítica do capability system)
Prioridade máxima: mint sem GRANT, rights leak/escalation, badge uniqueness,
CDT invariantes, cnode off-by-one, untyped retype sem validação.
Ficheiros: capability.rs, space.rs, cnode.rs, cdt.rs, untyped.rs, transfer_policy.rs

### Passo 2 — mm/ (memory-safety crítica)
PMM frame accounting/double-free, VMM mapping invariantes, page_table
unsafe, usercopy bounds, user_range validation, TLB protocol.
Ficheiros: pmm.rs, vmm.rs, address.rs, frame.rs, usercopy.rs, user_range.rs,
tlb*.rs

### Passo 3 — arch/x86_64/ (unsafe denso)
GDT/IDT/TSS invariantes, interrupts salvaguardas, SMP bootstrap,
syscall entry/exit, VMX/SVM hypervisor unsafe, HPET/pm_timer.
Ficheiros por sub-ordem: context, gdt, idt, tss, interrupts, syscall,
smp, vmx, svm, hypervisor/*, pre_if_*, timer, tsc_hpet_calibration,
ioapic, pic

### Passo 4 — sched/ (lógica de escalonamento)
Scheduler preempção, context_switch unsafe, TCB estados impossíveis,
placement, sc (scheduler class).

### Passo 5 — loader/ (parsing ELF hostil)
elf.rs parsing de ELF não-confiável: bounds, overflow, validação de
segmentos, entry point, spawn_user_process.

### Passo 6 — acpi/ (parsing de tabelas hostis)
madt, hpet, fadt, dmar, ivrs, mcfg, rsdp, sdt: bounds, checksums,
validação de comprimentos.

### Passo 7 — shared/ + bootloader/ + main.rs
boot_info ABI, syscall_abi, g3_contract, bootloader paging, main init.

## Critério de paragem de sessão

Commits feitos, ledger atualizado, estado consistente. Retomável por
relançamento com o ledger como estado.

## Verificação (comandos base, a confirmar no Cargo.toml)

- cargo check (default)
- cargo check --features "<principais>"
- cargo test (bateria host)
- fuzz harnesses relevantes 5s cada
- cargo fmt + cargo clippy antes de cada commit
