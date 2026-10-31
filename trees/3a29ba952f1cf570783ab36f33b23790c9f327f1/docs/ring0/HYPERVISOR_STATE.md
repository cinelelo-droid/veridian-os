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

**Atualização 2026-10-14 (lane04):** reprodução corrente obtida via WSL2-KVM
nested SVM (host AMD Ryzen 5 7500F; `kvm_amd nested=1`; QEMU
`-accel kvm -cpu host,+svm,+npt,+nrip-save`). Com o payload embutido e a
janela de 96 MiB (`linux-guest-96m`, pois o envelope de 256 MiB de QEMU só
expõe ~114 MiB de frames order-10 ao PMM), o smoke reporta
`result=InitReached`, `linux_version=true`, `init=true`, `failure=0x0` em
38.991 VM-exits. O boot chega a `Run /init as init process` e para por
design no marcador (stop_after_emulation); o marcador próprio do /init
("VeridianOS Linux guest init reached") não é alcançado neste profile.
Logs: kernel/logs/lane04/wsl2-kvm-linux-guest-run{2,3}.serial.txt.
Estado: Linux boot = **evidência corrente SVM**; init marcador do kernel
comprovado; marcador interno do /init ainda não exercitado.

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

## E3 — Auditoria de descritores launch/configure (2026-09-06, PLAN-PHASE8 8.7)

Escopo: uma passagem borned sobre os caminhos de launch/configure dos dois
backends — estado de GPR/CR/segmentos/tabelas de descritores à entrada e à
saída. Cabe em `vmx.rs` (configure_vmcs_host_state 2665, configure_vmcs_
guest_state 2726, configure_vmcs_linux_guest_state 2799, launch_smoke_guest
2407, launch_linux_guest_smoke 2503, handle_vmexit 2952, vmexit_stub 3273,
vmlaunch_entry 3341) e `svm.rs` (set_guest_segments_* 1108/1146/1190,
prepare_vmcb_linux_guest 2658, run_svm_linux_guest 2717, svm_vmrun_stub
3588). Regra do passo: só se corrige violação fail-closed; o resto
regista-se.

### Verificado correto (sem ação)

- Estado de entrada Linux CONSISTENTE entre backends: CR0_PE set (+NE;
  ET por fixed0 no VMX), segmentos flat 32-bit (G|D|P, código 9b, dados
  93), CPL 0, CR3 0 com NPT/EPT, DR7 reset 0x400, PAT default, RFLAGS
  reservados/0x2, LDTR unusable/16-bit conforme o modo. O guest real-mode
  do smoke VMX (PE/PG limpos, unrestricted guest) é INTENCIONAL e distinto
  do caminho Linux — não é defeito.
- Disciplina fail-closed: todos os VMCS writes via `vmwrite_checked`, VMCB
  via acessores `write_u*` com `field_ptr` bounds-checked; capabilities e
  payload validados ANTES de vmentry; falha de setup faz rollback com
  VMXOFF; ciclos de exits limitados (`LINUX_MAX_EXITS`); falha de avanço
  de RIP/NRIP para o guest (Stop) — nunca panic.
- GPRs nos exits: o stub VMX empilha/restaura os 15 GPRs (invariante
  documentado lock-step com `VmExitFrame`); o stub SVM carrega/devolve o
  frame em volta do VMRUN. Estado host SVM via VMSAVE/VMLOAD (inclui
  KERNEL_GS_BASE, GDTR/IDTR, segmentos, EFER); estado host VMX via VMCS
  host-state fields.
- Cobertura de exits simétrica: CPUID, IO, EPT/NPF, HLT, MSR em ambos;
  SVM adiciona SHUTDOWN e INVALID; exits desconhecidos param fail-closed.

### Achados registados (nenhum é violação fail-closed; nenhum corrigido)

- **F-E3-1 (LOW, latente → FIXED 2026-09-06, PLAN-PHASE9 9.3)**:
  `configure_vmcs_host_state` fixava o TR base do host em
  `tss_ptr_core(0)` — num AP o host retomaria com a TSS do CPU0. Corrigido:
  o TR base usa a TSS do core que LANÇA (`tss_ptr_core(current_cpu_index())`,
  com clamp do helper). Runtime em AP continua host-gated (VMX é BSP-only
  hoje; a correção torna o código correto para qualquer core).
- **F-E3-2 (LOW hoje; HIGH para R0.5 → FIXED 2026-09-06, PLAN-PHASE9
  9.3)**: os launches VMX correm agora pinados sob `without_interrupts`
  (o IF do host é re-armado a partir do estado guardado no return —
  VM-exit deixa RFLAGS no valor fixo 0x2 e nada mais o restaura), e o
  IA32_KERNEL_GS_BASE é guardado antes do ciclo e restaurado no
  `vmxoff_bsp` (ponto de teardown comum a todos os caminhos de launch).
  Nota ABI: RFLAGS para além do IF são caller-clobbered pelo ciclo de
  guest (valor fixo do VM-exit) — qualquer chamador R0.5 não pode assumir
  flags preservadas. SVM não é afetado (HSA/VMSAVE/VMLOAD cobre RFLAGS e
  KERNEL_GS_BASE).
- **F-E3-3 (INFO)**: limites GDTR/IDTR de entrada divergem para o guest
  Linux: VMX 0/0, SVM 0/0x3ff (protected_flat32). Ambos funcionais (o
  guest carrega as próprias tabelas); harmonizar no doc R0.5 (E2).
- **F-E3-4 (INFO)**: os dois conjuntos real-mode divergem — VMX marca
  LDTR unusable (bit 16); SVM real_mode marca LDTR present (0x0082) e TR
  16-bit busy (0x0083). Benigno; nota de harmonização R0.5.
- **F-E3-5 (INFO)**: o host state VMX captura CR3/GDTR/IDTR no MOMENTO do
  configure — correto porque configure→launch é imediato hoje; R0.5 deve
  revalidar ao launch num sistema em execução.

### Disposições F-E3-3/4/5 (PLAN-PHASE11 11.5, 2026-09-07 — doc-only)

- **F-E3-3 → DISPOSTO**: os limites GDTR/IDTR de entrada ficam
  **backend-private** na ABI comum — um guest Linux carrega as próprias
  tabelas de descritores à entrada, por isso a ABI não harmoniza estes
  campos. Registado na tabela §4 de `R0_5_COMMON_VIRTUALIZATION_ABI.md`
  (o documento continua UNRATIFIED).
- **F-E3-4 → DISPOSTO**: o conjunto de segmentos real-mode (bits de
  atributo LDTR/TR) é **backend-private**; o contrato de entrada da ABI
  comum cobre apenas os invariantes arquiteturais (PE/PG limpos,
  segmentos flat, CPL, RIP/RSP de entrada). A divergência benigna fica
  registada na tabela §4.
- **F-E3-5 → DISPOSTO**: a ABI comum passa a contratar que `Vcpu::run()`
  **revalida/re-captura o host state no momento do launch** (CR3,
  GDTR/IDTR, estado de interrompibilidade) sempre que configure→run não
  for atómico — a captura no configure só é válida porque o encadeamento
  hoje é imediato. Contrato anotado em §4 do documento R0.5.

Higiene de gate (sem mudança de código): `cargo check` com `hypervisor` e
com `hypervisor-linux-smoke` — 0 erros em ambos (2026-09-06).
