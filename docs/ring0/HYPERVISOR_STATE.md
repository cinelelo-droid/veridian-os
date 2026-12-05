# Hypervisor state
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Ser a referência factual única para VMX/EPT e SVM/NPT, separando código, compilação, histórico e runtime atual.

## Estado e âmbito

VMX e SVM são **Experimental** e feature-gated. Os gates hypervisor-vmx, hypervisor-svm, hypervisor-smoke e hypervisor-linux-smoke estão em kernel/Cargo.toml:8-21; o dispatch de boot está em kernel/src/main.rs:278-341.

## AMD SVM/NPT

- CPUID e VM_CR: svm.rs:1276-1364.
- EFER.SVME e HSAVE: enable_svme em svm.rs:3483-3497; write_vm_hsave_pa em 3500-3510.
- VMCB, IOPM/MSRPM, ASID e NPT: svm.rs:895-1264; Linux usa LINUX_ASID=2 em linha 148.
- Linux: launch_linux_guest_smoke, svm.rs:1523-1555, exige payload, NPT e NRIPS.
- Exits: CPUID, IOIO, MSR, NPF, HLT e shutdown; run_svm_linux_guest em svm.rs:2649.
- Uma vCPU, sem guest SMP, reboot, ABI Ring 3 ou cleanup comprovado de SVME/HSAVE.

### Evidência Linux

**Historical evidence only:** output.log:1611 contém Linux version 6.6.36. O mesmo run contém VMRUN, exits CPUID/I-O/MSR e milhares de VM-exits. Contudo output.log:3973 termina com linux_version=false init=false. Portanto:

> O backend SVM/NPT possui evidência histórica de execução do kernel Linux até à impressão da versão. O marcador /init não está comprovado pelo run auditado e permanece Unknown até reprodução atual.

linux-run2.log:12415 mostra outro run que termina antes de Linux version. Os logs não são reconciliados silenciosamente.

## Intel VMX/EPT

- Discovery: vmx.rs:2258 init_bsp_probe.
- VMXON: vmx.rs:2310; smoke sintético: 2350.
- EPT 4 KiB: Ept::map_4k, vmx.rs:986.
- Linux: launch_linux_guest_smoke, vmx.rs:2441-2532.
- VM-exit: handle_vmexit, vmx.rs:2881; stub asm, 3199; cleanup VMXOFF, 3350.
- Não há VPID/INVEPT, VMX em AP, guest SMP, reboot, ABI Ring 3 ou prova atual em Intel.

## Matriz de paridade

| Área | VMX | SVM |
| --- | --- | --- |
| Inicialização/state | Partially implemented | Partially implemented |
| Per-CPU, VM e vCPU objects | Missing/Scaffold | Missing/Scaffold |
| EPT/NPT e memória guest | Partially implemented | Partially implemented |
| Invalidation/ASID/VPID | Missing | Partially implemented |
| CPUID/I-O/MSR/HLT exits | Partially implemented | Partially implemented |
| Interrupt injection/APIC/timer/SMP | Missing | Missing |
| Shutdown/reboot/lifecycle | Partially implemented cleanup | Missing cleanup |
| Scheduler/Ring 3 interface | Missing | Missing |
| Linux boot | Unknown | Historical evidence only |
| Linux init/estabilidade | Unknown | Unknown |

## Limitações, decisões pendentes e atualização

KVM, WHPX e TCG são ambientes de teste, não componentes VeridianOS. Atualizar após build, run de hardware, mudança de exit ou decisão ABI.
