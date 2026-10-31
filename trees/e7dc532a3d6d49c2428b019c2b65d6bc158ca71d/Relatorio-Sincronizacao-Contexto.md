# Relatorio de Sincronizacao de Contexto

Data: 2026-07-08  
Workspace: `C:\Users\leo1l\.gemini\antigravity\scratch\veridian-os`  
Versao do projeto: `0.1.0` (Rust edition 2024, toolchain nightly)

---

## 0) Visao geral do workspace

VeridianOS e um microkernel x86_64 baseado em capabilidades, escrito em Rust (`no_std` no kernel e userland). O workspace **foi inicializado como um repositorio git** (atualmente na branch `master`).

### Membros do workspace (`Cargo.toml`)

| Crate | Target | Funcao |
|---|---|---|
| `shared` | host + bare-metal | ABI de syscalls, `BootInfo` |
| `kernel` (`veridian-kernel`) | `x86_64-unknown-none` | Microkernel |
| `bootloader` (`veridian-bootloader`) | `x86_64-unknown-uefi` | Boot UEFI |
| `init` | `x86_64-unknown-none` | Primeiro processo userland + bateria de testes |
| `libveridian` | `x86_64-unknown-none` | Biblioteca userland (syscalls, IPC, allocator) |
| `registry` | `x86_64-unknown-none` | Naming server (registo/lookup de servicos) |
| `llm_agent` | `x86_64-unknown-none` | Agente AI com `MicroTensor` |
| `vision_agent` | `x86_64-unknown-none` | Agente de visao (IPC zero-copy para LLM) |
| `read_elf` | host | Utilitario de inspecao ELF |

### Pipeline de build e boot

- Build/boot correto via `tools/create-disk.ps1` e `tools/run-qemu.ps1`.
- `cargo build --workspace` (host) **nao funciona** — conflito `std`/`no_std` no crate `scroll` (dependencia transitiva do bootloader).
- Cada componente bare-metal requer `RUSTFLAGS` com linker script proprio (`init/linker.ld`, `agent.ld`, `kernel/linker.ld`).

---

## 1) Estado atual da arquitetura (x86_64)

### MMU / Paging
- Paging x86_64 de 4 niveis ativo (PML4 -> PDPT -> PD -> PT).
- Kernel higher-half e direct map fisico ativos.
- VSpace por processo ativo com ownership tracking.
- Syscalls `SYS_VSPACE_CREATE` e `SYS_VSPACE_MAP_FRAME` ativos.
- Demand paging e VM pager validados no `init` (Phase 8).

Ficheiros-chave:
- `kernel/src/mm/vmm.rs`
- `kernel/src/mm/pmm.rs`
- `kernel/src/mm/address.rs`
- `kernel/src/loader/mod.rs`
- `kernel/src/syscall/mod.rs`

### GDT / TSS / IDT / Scheduler / SMP
- GDT/TSS/IDT ativos (256 vetores).
- PIT/PIC ativos para preempcao; caminho `syscall`/`sysret` funcional.
- Scheduler preemptivo funcional com suporte a migracao de threads (`SYS_TCB_MIGRATE`).
- SMP: arranque de AP cores validado em QEMU (4 cores, LAPIC timer calibrado).
- Plano de controlo AI (`SYS_POLICY_INJECT`, telemetria) integrado no kernel e exercitado pelo `AI-DAEMON` userland.

Ficheiros-chave:
- `kernel/src/arch/x86_64/gdt.rs`
- `kernel/src/arch/x86_64/tss.rs`
- `kernel/src/arch/x86_64/idt.rs`
- `kernel/src/arch/x86_64/syscall.rs`
- `kernel/src/arch/x86_64/smp.rs`

### IPC, capabilidades e servicos userland embutidos
- Modelo de capabilidades (retype, mint, move, revoke, CSpace/CNode) operacional.
- IPC com transferencia de caps e notificacoes.
- Servicos embutidos no `init` via seccoes linker dedicadas:
  - `.echo_srv.text`
  - `.registry_srv.text`
  - `.shmem_srv.text`
  - `.console_srv.text`
  - `.shell.text`

Ficheiros-chave:
- `kernel/src/cap/space.rs`
- `init/linker.ld`
- `init/src/registry_srv.rs`

---

## 2) Hardening de seguranca (mantido)

Objetivo: remover telemetria sensivel e instrumentacao temporaria de kernel.

### CSpace / Retype (`kernel/src/cap/space.rs`)
- Removido switch temporario de `CR3` no wrapper publico de `retype_into_slot`.
- Removidas leituras cruas de memoria e dump de `kernel_rsp` (`gs:[8]`).
- Erro de untyped mantido deterministico com log minimo.
- Removida telemetria sensivel de `alloc_untyped` no caminho operativo.
- API publica `debug_check_untypeds(tag)` removida.

### Loader kernel (`kernel/src/loader/mod.rs`)
- Removidas chamadas de `debug_check_untypeds(...)`.
- Removido dump detalhado de page tables no spawn de user process.
- Mantidos logs operacionais de alto nivel (spawn, stacks, entrypoint, initramfs map).

Resultado: reducao de exposicao de enderecos internos em logs, sem alterar politica de direitos/capabilidades.

---

## 3) Fase Multi-Process + Servico User-Mode (concluida)

Estado: **implementado e validado** (desde maio/2026, mantido).

### Implementacao no `init`
- Servico echo em `.echo_srv.text` com marcadores `ECHO_SRV_PAYLOAD_START` / `ECHO_SRV_PAYLOAD_END`.
- Copia de payload por paginas (janela fixa, max 8 paginas) para VSpace dedicado.
- CSpace dedicado (`CPTR_ECHO_CSPACE_ROOT=20`): slot 0 = self CNode, slot 1 = endpoint echo.
- TCB com `vspace_root` e `cspace_root_cptr` dedicados.
- Layout CPtrs root: `17/18/20/21` (endpoint, TCB, CSpace root, code frames).
- Teste negativo de isolamento: child tenta `SYS_WAIT` em cap nao delegado -> `u64::MAX`.
- Cleanup robusto em sucesso/falha.

### Link estatico do `init` (resolvido)
Flags aplicadas em `create-disk.ps1`:
- `-C relocation-model=static`
- `-C code-model=small`
- `-C link-arg=-static`
- `-C link-arg=--no-dynamic-linker`

---

## 4) Fase AI / Agentes Userland (implementado)

Estado: **implementado e a compilar; validacao QEMU completa pendente**.

### Novos componentes

**`libveridian`** — biblioteca userland partilhada:
- Wrappers de syscall (`syscalls.rs`, 327 linhas).
- IPC tipado (`ipc.rs`) com `OP_REGISTER`, `OP_LOOKUP`, `OP_PROCESS`.
- Layout CSpace filho: slots 0–3 (self, registry, scratch frame, self endpoint).
- Allocator heap via `linked_list_allocator`.

**`registry`** — naming server standalone (130 linhas):
- Ate 32 servicos; operacoes `OP_REGISTER` / `OP_LOOKUP` via IPC reply-recv.

**`llm_agent`** (644 + 599 linhas `microtensor.rs`):
- Heap dinamico (16 MB em `0x5000_0000_0000`).
- Pesos safetensors zero-copy mapeados em `0x6000_0000_0000`.
- `MicroTensor`: `from_safetensors_ptr`, `matmul`, activacoes (relu/sigmoid/tanh).
- Registo no naming server; aguarda IPC do `vision_agent`.

**`vision_agent`** (94 linhas):
- Lookup de `llm_agent` via registry (retry loop).
- Map de scratch frame; envia payload + cap de frame via `OP_PROCESS`.

### Loader de agentes (`init/src/loader.rs`, 332 linhas)

`spawn_agent(elf_data, safetensors_data, agent_idx, is_registry)`:
1. Cria VSpace, TCB e CNode (12-bit radix) dedicados.
2. Injeta caps: self TCB, registry endpoint, self endpoint, scratch frame.
3. Carrega segmentos ELF `PT_LOAD` via janela scratch (`0x7000_0000_0000`).
4. Opcionalmente mapeia `dummy.safetensors` em `0x6000_0000_0000` (agente LLM).
5. Configura e arranca TCB.

Slots por agente: `cnode = 200 + idx*10`, `tcb = 201 + idx*10`, frames a partir de slot 500.

### Initramfs (`tools/create-disk.ps1`)

Pipeline automatizado:
1. Build de `registry`, `llm_agent`, `vision_agent` com `agent.ld`.
2. Geracao de `target/dummy.safetensors` via `tools/generate_dummy.py` (tensor 64x64 F32).
3. Criacao de `target/initramfs.tar` (ustar): `registry.elf`, `llm_agent.elf`, `vision_agent.elf`, `dummy.safetensors`.
4. Bootloader carrega `\\EFI\\veridian\\initramfs.tar` para memoria fisica.
5. Kernel mapeia initramfs em `0x6000_0000_0000` e passa `(ptr, size)` ao `init` via `_start`.
6. `init` (role tx, `arg0=1`) faz parse TAR zero-allocation (`init/src/tar.rs`) e spawna agentes **antes** de `sender_loop`.

---

## 5) Fase Hypervisor (Fase 11 / 11.5) - Linux Guest Payload (ATIVO)

Estado: **Em desenvolvimento / Validacao (Trabalho ativo atual).**

### Objetivos
- Executar um *guest* headless Linux minimo x86_64 atraves de virtualizacao por hardware (VMX/SVM) sobre o VeridianOS.
- Utiliza um `bzImage` (via Buildroot) e um `initramfs.cpio` reduzido. O objectivo deste *smoke test* e ver a string `"VeridianOS Linux guest init reached"` na consola do guest.

### Detalhes Tecnicos e Configuracao
- Ficheiros esperados do guest: `kernel/payloads/linux/bzImage` e `kernel/payloads/linux/initramfs.cpio`.
- Memoria RAM do guest esta limitada a 128 MiB. Nao havera acesso PCI, virtio, GPU ou rede neste estagio.
- Parametros do kernel controlados pela framework VMX de VeridianOS: `console=ttyS0,115200 earlyprintk=serial,ttyS0,115200 nokaslr init=/init panic=1 nosmp`.

### Ficheiros-chave:
- `kernel/src/arch/x86_64/svm.rs` e `vmx.rs` (onde decorre a maior parte das alteracoes locais nao-comitadas).
- Script de teste: `tools/run-qemu.ps1 -NoGraphic -LinuxGuestSmoke -LinuxGuestDebug -LinuxGuestEmbeddedPayload`.

---

## 6) Extensao da bateria de testes do `init`

O `sender_loop` agora conta com cerca de **4 850 linhas**, com fases validadas incluindo:
- Multiplexacao e IPC.
- I/O ports, interrupcoes e telemetria (Ring 3).
- Demand paging.
- PS/2 keyboard driver userland (Implementado).
- Console server e shell interativo (Implementado).

Servico registry embutido (`registry_srv.rs`) continua disponivel para testes in-process; o naming server standalone e a via preferida para agentes ELF.

---

## 7) Gate de rollout multiprocesso (concluido)

- **Fase A** (robustez com gate): concluida.
- **Fase B**: multiprocesso **ligado por default** no `init`.
- `init/Cargo.toml`: `default = ["experimental-multiprocess"]`.
- ABI de syscalls em `shared/src/syscall_abi.rs` (215 linhas): convencao de erro `u64::MAX` mantida.

---

## 8) Validacao objetiva (execucao atualizada)

### Sanidade estatica
- Secoes linker dedicadas confirmadas em `init/linker.ld`.
- Layout multiprocesso mantido.
- Instrumentacao antiga removida.

### Build matrix (Julho/2026)

| Comando | Modo | Resultado |
|---|---|---|
| `veridian-bootloader` / `x86_64-unknown-uefi` | release | **OK** |
| `veridian-kernel` / `x86_64-unknown-none` | debug | **OK** (warnings menores) |
| `veridian-kernel` / `x86_64-unknown-none` | release | **OK** (O bloqueio com `dispatch` foi resolvido) |
| `init` / `x86_64-unknown-none` (+ linker flags) | debug/release | **OK** |
| `registry`, `llm_agent`, `vision_agent` (+ `agent.ld`) | release | **OK** |
| `cargo build --workspace` | debug | **FALHA** — conflito lang item `core`/`scroll` |

### Repetibilidade multiprocesso
- Validacao QEMU em execucoes headless continua com testes core a passar. A pipeline completa initramfs com os agentes em runtime pode precisar de mais validacao.

---

## 9) Metricas atuais de codigo

| Ficheiro | Maio/2026 | Julho/2026 |
|---|---:|---:|
| `kernel/src/syscall/mod.rs` | 2 325 | **2 864** |
| `init/src/main.rs` | 1 725 | **4 566** |
| `kernel/src/loader/mod.rs` | 99 | **131** |
| `kernel/src/cap/space.rs` | 759 | **951** |
| `init/src/loader.rs` | — | **332** |
| `init/src/registry_srv.rs` | — | **309** |
| `init/src/tar.rs` | — | **75** |
| `libveridian/src/syscalls.rs` | — | **327** |
| `registry/src/main.rs` | — | **130** |
| `llm_agent/src/main.rs` | — | **644** |
| `llm_agent/src/microtensor.rs` | — | **599** |
| `vision_agent/src/main.rs` | — | **94** |
| `shared/src/syscall_abi.rs` | — | **215** |
| `kernel/src/arch/x86_64/smp.rs` | — | **375** |

Total aproximado de ficheiros fonte Rust no projeto cresceu consideravelmente de ~68 para **159 ficheiros `.rs`**.

---

## 10) Divida tecnica e proximos passos

1. **Aprimorar Framework VMX/SVM (Fase 11 e 11.5)** — Avancar e estabilizar o suporte do Hypervisor para executar o Linux Guest Payload. Integrar local changes ainda por comitar de `kernel/src/arch/x86_64/mod.rs` e submodulos.
2. **Validar pipeline initramfs end-to-end** — Execucao QEMU para assegurar spawn de agentes ELF e IPC entre eles e os hipervisores convidados, se viavel.
3. **Reduzir verbosidade debug** — macros `[SYSCALL DBG]` comentadas mas ainda presentes; considerar feature flag.
4. **Adicionar README** — documentar pre-requisitos (nightly, llvm-tools, QEMU, OVMF) e fluxo `create-disk` / `run-qemu`.
5. **`cargo build --workspace`** — separar dependencias host (`read_elf`) ou resolver conflito `scroll`/`std`.

---

## 11) Snapshot final

- Microkernel x86_64 maduro com paging, capacidades (caps), IPC, SMP, e scheduler.
- **Desenvolvimento ativo** da funcionalidade de Hypervisor VMX/SVM (Fase 11/11.5) visando arrancar Linux *headless* em *nested virtualization*.
- Bloqueio de compilacao `release` do Kernel resolvido, build geral da base de codigo encontra-se estavel.
- Codigo de userland AI e servicos foi imensamente expandido, com o total do repo a ultrapassar os 150 ficheiros Rust.
