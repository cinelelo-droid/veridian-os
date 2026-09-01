# Hardening Findings — Agente A

Data de início: 2026-09-01
Worktree: C:/Users/leo1l/veridian-hardening-A-wt
Branch: hardening-A
Base: 09b9c914e08496c3efd773bd0519f7246d955074 (phase5-reconciled HEAD)

Escopo: NÚCLEO DO KERNEL
  kernel/src/arch/x86_64/  (context, gdt, idt, interrupts, smp, syscall,
                            vmx, svm, hypervisor, pre_if_hpet)
  kernel/src/acpi/         (madt, hpet, pm_timer, tables)
  kernel/src/mm/           (address, pmm, vmm, page_table)
  kernel/src/sched/        (scheduler, thread, context_switch)
  kernel/src/loader/       (elf, spawn_user_process)
  kernel/src/cap/          (capability, space, cnode, cdt, untyped)
  kernel/src/main.rs
  shared/
  bootloader/

## Imprescindíveis acumulados para Phase 6
(vazio — atualizar à medida que findings são classificados)

## Findings

