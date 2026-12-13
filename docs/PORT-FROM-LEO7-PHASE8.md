# Port das correções do fork leo7 (Phase 8) — triagem

- **Data:** 08/12/2026
- **Ramo de trabalho:** `claude/port-leo7-phase8-audit`
- **Base verificada:** `origin/integration-next` @ `19fbe644eefdbf576c007dc49de772c6b629405d`
  (ramo remoto com o commit mais recente à data, 07/12/2026)
- **Origem dos findings:** auditoria ao fork antigo `leo7martins/veridian-os`,
  ramo `solo-integration`, base `e34950b` (~6 meses atrás deste repositório).
- **Âmbito:** só leitura e triagem documental do código atual. **Nenhum
  código foi portado.** Nenhum gate (build/teste/QEMU) foi executado:
  as classificações vêm da leitura do código citado abaixo.

Legenda: **APLICA-SE** = o defeito ainda existe no código atual;
**JÁ CORRIGIDO** = existe uma correção equivalente (com o ID local
citado); **NÃO EXISTE** = o código mudou/foi removido de forma que o
finding deixou de fazer sentido. Caminhos relativos a `kernel/src/`
exceto quando indicado.

## Resultados

| Finding | Estado | Evidência (ficheiro:linha) | Notas / residual |
|---|---|---|---|
| **SEC1** FMASK só IF + sem `cld` | **JÁ CORRIGIDO** | `arch/x86_64/syscall.rs:120-131` (FMASK = `0x47700` = IF\|TF\|DF\|IOPL\|NT\|AC, F-22-11); `arch/x86_64/syscall.rs:157` (`cld` em `syscall_entry`); `arch/x86_64/idt.rs:131` (`cld` em `isr_common_stub`) | `vmexit_stub` (`arch/x86_64/vmx.rs:1940-1965`) não tem `cld`, mas o VM-exit VMX carrega RFLAGS=0x2 (DF=0) por hardware e o `#VMEXIT` SVM repõe as RFLAGS do host. Opcional: `cld` defensivo (1 linha). FMASK aqui é um superconjunto da correção leo7 (inclui IOPL). |
| **M1 double-free** destroy_vspace vs destroy_cspace; PMM.free sem verificação | **JÁ CORRIGIDO** | `mm/vmm.rs:2942,2965,2999` (leaves 1G/2M/4K com `cap_owns_phys` nunca são libertadas pelo walk, NEW-2 §19.C2); `cap/space.rs:17676-17740` (`free_frame_object`: só `ParentRef::None` volta ao PMM, carved fica com o Untyped); `mm/pmm.rs:1293-1349` (`free` recusa `NotOwned` fora de segmentos geridos — MMIO não entra na free list — e `DoubleFree`/`OrderMismatch` pelo detector) | Modo degradado do detector faz *park* (leak contado) em vez de aceitar. |
| **M1 zeroing** retyped / stacks de componentes / MAP_ANON | **APLICA-SE (parcial)** | Retype Frame: zerado em `cap/space.rs:3787-3827` (F-UR-1). MAP_ANON: zerado em `syscall/mod.rs:7127-7136` (F-22-13). Stack do loader: zerada em `loader/mod.rs:71-73`. **Stack de componentes: NÃO zerada** — `component/consumer.rs:824-866` aloca com `pmm.allocate(0)` e mapeia USER\|WRITABLE sem `write_bytes`; `PMM::allocate` (`mm/pmm.rs:1254`) não zera. | Fuga de conteúdo de frames reciclados para ring 3 em cada componente lançado pelo manifesto. Correção pequena: zerar cada frame via direct map antes de `map_page` (padrão de `loader/mod.rs:62-73`). |
| **F-4** copy_to_user_in_vspace ignora writable | **JÁ CORRIGIDO** | `mm/usercopy.rs:430-441` (exige `WRITABLE\|USER` na leaf + U/S em todos os níveis, F-MM-1-5) | Residual menor: o bit R/W dos níveis intermédios não é verificado (só U/S). Hoje as tabelas intermédias são criadas com `TABLE_FLAGS` (RW), pelo que não é explorável no código atual. |
| **F-5** map_page_no_flush sem PAGE_TABLE_EDIT_LOCK; EPT/NPT via `&'static mut` | **APLICA-SE (parcial)** | `mm/vmm.rs:1007-1024` (`map_page_no_flush` não toma `PAGE_TABLE_EDIT_LOCK`, ao contrário de `map_page` em `mm/vmm.rs:1036`); chamadores `iommu/intel_vtd.rs:1872-1873` e `iommu/amd_vi.rs:664-672` só têm `VMM.lock()`. EPT/NPT: `arch/x86_64/vmx.rs:2198` e `arch/x86_64/svm.rs:967` continuam a devolver `&'static mut [u64;512]`, fora do lock de edição. | Os chamadores atuais de `map_page_no_flush` editam a metade de kernel no arranque do IOMMU; o risco é concorrência com outro editor da mesma tabela de kernel. EPT/NPT são por-VM e serializadas por `&mut self` (`vm.rs:1210-1290`), sem partilha com tabelas de processo — risco baixo, mas o padrão `&'static mut` permanece. |
| **cap/space add_mapping** descarta a 5.ª mapping com PTE instalada | **JÁ CORRIGIDO** | `cap/space.rs:480-507` (`add_mapping` devolve `Err`, F-20-5); pré-verificação `has_mapping_capacity` em `syscall/mod.rs:2204,4730`, `cap/space.rs:9353`; rollback do PTE em `Err` em `syscall/mod.rs:2216-2227,4753-4763`, `cap/space.rs:9531-9541` | — |
| **P1** CALL com timeout mantém a ligação de resposta; `syscall_frame` nunca reposto; copyout do sender log-and-lose | **JÁ CORRIGIDO** | Ligação: `sched/tcb.rs:355-360` (`reply_thread` limpo em timeout/destroy/morte), `syscall/mod.rs:278-290` (`resolve_displaced_reply_debt` com geração, F-IT-REV-4), `ipc_wait_seq` nos eventos de timer (`sched/scheduler.rs:3143-3146`). `syscall_frame`: reposto a 0 no fim de `dispatch` (`syscall/mod.rs:40-56`, F-FE-8). Copyout: erro tipado `SYS_ERR_IPC_COPYOUT` + `ipc_copyout_mitigate` (`syscall/mod.rs:609-652,1359-1372`) | Recomenda-se um teste E2E de "resposta tardia após timeout" para confirmar a disposição no perfil atual. |
| **D3** badge errado em SYS_CALL / REPLY_RECV; asm IPC sem clobber r8/r10/r13 | **JÁ CORRIGIDO** (kernel e asm IPC) | Kernel: `syscall/mod.rs:5385-5393,5519-5527` (badge do cap do remetente, F-ULIB-1-1), `syscall/mod.rs:6005-6018` (REPLY_RECV lê `ipc_badge` do remetente). libveridian: todos os stubs IPC declaram r8/r10/r13 (`libveridian/src/syscalls.rs:13-26,52-65,161-172,189-...`) | **Residual (fora de IPC):** `vcpu_run` (`libveridian/src/syscalls.rs:779-790`) não declara `r10`; `vm_reset` (`libveridian/src/syscalls.rs:1054-1063`) não declara `r8` nem `r10`. Só é bug se o caminho de saída do kernel escrever esses registos nessas syscalls — confirmar antes de portar. |
| **S1 / AUD-055** thread de saída Ready antes de `switch_to`; TCB_DELETE concorrente | **JÁ CORRIGIDO** | `sched/tcb.rs:246-252` (`switch_out_pending: Option<cpu>`); marcado sob ambos os locks em `sched/scheduler.rs:2491-2509`; gates de delete em `sched/scheduler.rs:5473-5480` (preflight) e `5661-5670` (autoritativo) | — |
| **R2** `cas_or_classify_progress` devolve WrongState quando outro helper já avançou | **APLICA-SE** (modelo) | `arch/x86_64/bootstrap_slot.rs:1073-1107`: no ramo `Err(observed)` volta a chamar `classify_advance(observed, …, predecessor, …)`, que devolve `WrongState` (`bootstrap_slot.rs:619-622`) quando `observed.state() == successor`. O teste `kernel/tests/r01a-host/src/lib.rs:7701-7757` foi **relaxado** para aceitar `WrongState` em vez de corrigir o modelo. | Os chamadores de produção em `smp.rs` tratam a rejeição como "outro helper completa" e esperam — sem impacto funcional conhecido, mas o contrato do modelo continua errado. Correção: tratar `observed.state()==successor` (mesma época, não terminal) como `Ok(observed)`. |
| **AUD-050** `authorize` aceita `DmaPermissions{false,false}` | **JÁ CORRIGIDO** | `platform/broker/authority.rs:564-566` (recusa `PROHIBITED` = `{read:false,write:false}`, definido em `:377-380`) | — |
| **AUD-047** amd_vi `flush_domain` retorna após a 1.ª unidade; intel_vtd pára no 1.º erro | **AMD: JÁ CORRIGIDO · Intel: APLICA-SE** | AMD: `iommu/amd_vi.rs:544-611` itera todas as unidades (comentário AUD-047 em `:605`). Intel: `iommu/intel_vtd.rs:1725-1744` (`flush_domain`) e `:1751-1765` (`flush_global`) usam `?` dentro do `for unit` — um erro na unidade N deixa as unidades N+1.. por invalidar. | Correção: continuar o ciclo, guardar o primeiro erro e devolvê-lo no fim (como no AMD). |
| **Lane I** contexto VT-d sempre 4 níveis sem SAGAW; IOAPIC sem lock; fault records em 0x40/0x48 | **JÁ CORRIGIDO** | SAGAW: `iommu/intel_encoding.rs:163-171`, seleção de AGAW em `iommu/intel_vtd.rs:435-455` e profundidade do SLPT pelo `aw` cacheado (`iommu/intel_vtd.rs:702-712`, aw=1/39-bit no QEMU). IOAPIC: `arch/x86_64/ioapic.rs:19-27` (`IOAPIC_LOCK`, F-ARCH-1-5), usado em `:182,218`. FRO: `iommu/intel_vtd.rs:174-182,1699-1703,2032` (`caps.frcd_offset`, FRO*16) | — |
| **Sched a)** eventos de timer expirados re-enfileiram threads obsoletos | **JÁ CORRIGIDO** | `sched/scheduler.rs:3128-3146` (estado + `ipc_deadline` + `ipc_wait_seq` + `generation`), `sched/scheduler.rs:3363-3374` (`timer_event_live`) | — |
| **Sched b)** timer antigo expira uma espera IPC posterior | **JÁ CORRIGIDO** | idem (`ipc_wait_seq` re-carimbado a cada arm, `sched/scheduler.rs:3513`) | — |
| **Sched c)** `set_thread_priority` corrompe as ready queues | **JÁ CORRIGIDO** | `sched/scheduler.rs:4209-4268`: `CORE_QUEUES[cpu]` + `THREADS[idx]` sob `without_interrupts`, revalidação de `assigned_cpu`/geração, remoção da fila antes de mudar a prioridade (`remove_from_ready_queues_inner`, `:4267`) | — |
| **Sched d)** SYS_POLICY_INJECT aceita qualquer period/budget | **JÁ CORRIGIDO (parcial)** | `syscall/mod.rs:9815-9820` (recusa `period==0` e `budget>period`); cap Tcb WRITE + isolamento em `:9799-9803` | Sem período mínimo nem recusa de `budget==0`; avaliar se é política desejada antes de portar mais. |
| **Sched e)** `reap_exited_thread` faz unmap numa VSpace já destruída | **JÁ CORRIGIDO** | `sched/scheduler.rs:6526-6547` (destroy primeiro, depois delete); `sched/scheduler.rs:5888-5925` consulta `vspace_registration_state_at(root, gen)` e salta o unmap quando a VSpace já foi destruída (stack reclamada com as tabelas) | — |
| **Sched f)** sob `r02b-i1-logical-topology`, `current_cpu_index()` usa spin mutex partilhado com o timer | **APLICA-SE** | `mm/tlb.rs:236-241` → `current_logical_cpu_id` (`mm/tlb.rs:221-232`) → `smp::r02bi1_topology()` (`arch/x86_64/smp.rs:410-416`) faz `R02BI1_FROZEN_TOPOLOGY.lock()` (`spin::Mutex`, `smp.rs:394`) **sem** `without_interrupts`. É chamado do ISR (`arch/x86_64/interrupts.rs:244,495,569`) e de contexto de thread com IF=1 (ex.: `syscall/mod.rs:63`). Só `send_ipi_to_logical` foi protegido (F-IRQ-2, `smp.rs:2564-2577`). | Auto-deadlock no mesmo CPU se o timer interromper um holder. A topologia é congelada após o boot: correção recomendada é publicar a topologia num `Once`/atómico de leitura sem lock (ou envolver a leitura em `without_interrupts`). |

## Resumo

- **APLICA-SE (5):** M1-zeroing (stack de componentes), F-5 (parcial),
  R2 (modelo), AUD-047 do lado Intel, Sched f) (`current_cpu_index`).
- **JÁ CORRIGIDO (13):** SEC1, M1 double-free, F-4, add_mapping, P1, D3,
  S1/AUD-055, AUD-050, AUD-047 AMD, Lane I, Sched a/b/c/e (d parcial).
- **NÃO EXISTE:** nenhum — todos os pontos têm código correspondente.
- **Residuais menores** (não eram findings leo7): `cld` em `vmexit_stub`;
  clobbers r8/r10 em `vcpu_run`/`vm_reset` da libveridian; R/W intermédio em
  `copy_to_user_in_vspace`; mínimos de period/budget em `SYS_POLICY_INJECT`.

## Prioridade de port recomendada

1. **Zeroing da stack de componentes** (`component/consumer.rs`) —
   segurança/isolamento (fuga de dados entre domínios), correção pequena e local.
2. **`current_cpu_index` sob `r02b-i1-logical-topology`** — deadlock com
   IF=1; afeta estabilidade SMP (RUN-01 / F-E2E-SOAK-2 merece ser comparado
   com este achado).
3. **AUD-047 Intel** — invalidação IOTLB incompleta em multi-unidade
   (isolamento DMA).
4. **F-5 `map_page_no_flush`** — tomar `PAGE_TABLE_EDIT_LOCK` (respeitando a
   ordem CAP_SPACE → EDIT → PMM já documentada em `mm/vmm.rs`).
5. **R2 modelo** e residuais (libveridian VM clobbers, `cld` em `vmexit_stub`).

SEC1, double-free, badge (D3) e F-4 — prioridades de segurança à partida —
**já estão corrigidos** nesta base e não precisam de port.

Cada port deve seguir o critério do `AGENTS.md` §8 (ramo de destino, teste de
regressão, gates executados com perfil/backend, revisão de concorrência).

## Port executado (08/12/2026) — itens 1 a 3

Pedido do utilizador: portar os itens 1–3 da lista de prioridade para
`integration-next`. Commit no ramo `claude/port-leo7-phase8-audit`
(base `integration-next` @ `19fbe644e`).

| # | Finding | Alteração |
|---|---|---|
| 1 | M1-zeroing — stack de componentes | `kernel/src/mm/usercopy.rs`: novo helper seguro `zero_owned_frame_4k(phys)` (alinhamento + `checked_add` do direct map; gated a `target_os="none"` + `component-manifest`, o seu único chamador). Fica fora de `mm::pmm` porque o pin F-UR-1 mantém o PMM sem sítios de scrub. `kernel/src/component/consumer.rs`: cada frame da stack é zerado depois de alocado e **antes** de `map_page`; se falhar, todo o array volta ao PMM por `unwind_spawn` (nenhum frame está mapeado nesse ponto). O módulo mantém `#![forbid(unsafe_code)]`. |
| 2 | Sched f) — `current_cpu_index` com topologia lógica | `kernel/src/arch/x86_64/smp.rs`: `r02bi1_topology()` e `r02bi1_publish_topology()` passam a adquirir `R02BI1_FROZEN_TOPOLOGY` dentro de `without_interrupts` (IF reposto no fim, correto também a partir de ISR). Fica com a mesma regra que F-IRQ-2 já aplicava a `send_ipi_to_logical` (onde o encadeamento é inofensivo). |
| 3 | AUD-047 Intel | `kernel/src/iommu/intel_vtd.rs`: `flush_domain` e `flush_global` tentam **todas** as unidades VT-d; o primeiro erro é guardado e devolvido no fim do ciclo (como `amd_vi::flush_domain`). |

### Gates executados

Ver a secção "Resultados dos gates" abaixo (comandos, perfil e limites).
Commits: `7a80412e9` (ports), um commit seguinte que move o helper para `mm::usercopy` e um commit de realinhamento dos pins r01a.

## Resultados dos gates (08/12/2026)

Ambiente: contentor Linux, toolchain `nightly-2026-09-02`, QEMU 8.2 TCG
(q35, `-smp 1`, OVMF). Base de comparação: `19fbe644e`.

| Gate | Comando | Resultado |
|---|---|---|
| Builds do kernel | `cargo build -p veridian-kernel --target x86_64-unknown-none` com as features: por omissão, `component-manifest`, `iommu-program`, `r02b-i1-logical-topology`, `pci-program,component-manifest` | Sem erros nem avisos novos. |
| Suíte host r01a (base) | `R01A_HOST_REPO_ROOT=<base> RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` | 14645 passados, **1474 falhados** (preexistentes). |
| Suíte host r01a (port) | idem, no HEAD do ramo, com a árvore limpa | 14643 passados, 1476 falhados. **Nenhuma falha nova de conteúdo**; nenhuma das preexistentes foi corrigida. As 2 a mais são `r_rev_w21_{cf9_reset,console_open}::zero_unowned_production_bytes`, pins de âmbito de lane que verificam `git diff <último merge>..HEAD` e falham com qualquer commit de produção feito em cima de um merge; voltam a passar depois de o ramo ser integrado via merge. |
| Pins realinhados | `r_audit_iommu2` (spine 9558 → 9581), `r_rev_w16_unsafe_docs` (blocos `unsafe` 745 → 746, total 876 → 877 / 846 → 847, marcadores 807 → 808, cobertura de lane 68 → 69) | Verdes após o realinhamento; cada célula mantém a nota `Re-aim` anterior. |
| Boot smoke TCG | `tools/check-boot-smoke.sh` (features `r02b-i1-logical-topology,pci-program,iommu-program-confirm`) | **PASS** (modo claimed): prompt, `ls`, `ps`, `run bye 7`, `run nosuchprobe`, sem linhas proibidas. Exercita os itens 2 e 3. |
| Boot smoke + `component-manifest` | idem, `--features …,component-manifest` | BOOT-FAIL por timeout: `[CM] rejected reason=cm-manifest-missing`. O perfil do smoke não coloca um manifesto de componentes no ESP, e o caminho é fail-closed antes de qualquer spawn. **O item 1 não foi exercitado em runtime**; não se correu este perfil na base para comparação. |

Limitações: a suíte host não inclui os ficheiros alterados (serve de
não-regressão); não há teste de regressão dedicado a nenhum dos três ports;
não houve execução em SMP (>1 CPU), KVM nem hardware real com várias unidades
VT-d.

## Port executado (ramo `lane/p8`) — item 5: R2 e residuais

Base: `integration-next` @ `31004839c`. Ramo local `lane/p8`.

| Alteração | Ficheiro |
|---|---|
| R2: `cas_or_classify_progress` devolve `Ok(word)` quando a palavra observada (antes do CAS ou após um CAS perdido) está na mesma época, não é terminal e já está em `successor` **ou além dele** na cadeia de commit (um helper lento pode ver a cadeia já completa — observado em corrida real como `WrongState{OnlineCommitted}`). Época errada, terminal, predecessor errado e transição inválida mantêm-se rejeitados. | `kernel/src/arch/x86_64/bootstrap_slot.rs` |
| Teste do cenário 12 (`threaded_commit_duplicate_effects_advance_once`) estrito outra vez: os dois helpers têm de devolver `Committed{epoch}`. O r01a-host inclui o ficheiro de produção por `#[path]` (sem cópia espelhada). | `kernel/tests/r01a-host/src/lib.rs` |
| `cld` defensivo no início de `vmexit_stub` (VMX). No `#VMEXIT` SVM o código continua inline em `svm_vmrun_stub`, sem chamada a Rust antes de regressar ao chamador, e o RFLAGS do host é reposto pelo hardware; não foi alterado. | `kernel/src/arch/x86_64/vmx.rs` |
| `vcpu_run` declara `r10`; `vm_reset` declara `r8` e `r10` como clobbered. Leitura do kernel: o ramo lento repõe r8/r9/r10 da `SyscallFrame`; `SYS_VCPU_RUN` escreve rdx/r8/r9 e `SYS_VM_RESET` só rdx, portanto a declaração é defensiva (inofensiva). | `libveridian/src/syscalls.rs` |
| Pins de contagem de linhas re-aimados (notas `Re-aim (p8)`): `LIBVERIDIAN_SYSCALLS_RS_LOC` 2367→2370, `r_audit_fault_entry` 33963→33966, `r_audit_vmx_worldswitch` 33215→33218, `r_audit_irq_ipi` 177554→177572. | `kernel/tests/r01a-host/src/` |

Os chamadores de produção em `smp.rs` (`help_commit_chain`) tratam rejeição como "outro helper completa"; `Ok` é compatível (o ciclo seguinte vê `OnlineCommitted` e devolve `Committed`).

### Gates executados

- `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` (executado fora do worktree, por causa do `build-std` do `.cargo/config.toml`): base 14649 ok / 1472 falhados; `lane/p8` 14647 ok / 1474 falhados. Diferença de conjunto: só `r_rev_w21_{cf9_reset,console_open}::zero_unowned_production_bytes` (esperado: pins de âmbito falham com qualquer commit de produção sobre um merge). Nenhuma falha pré-existente foi corrigida. Listas em `/home/user/runs/p8-fail-{base,head}.txt`.
- Cenário 12: 300/300 execuções verdes; filtro `r02bi` 108/108.
- `cargo build -p veridian-kernel --target x86_64-unknown-none` (por omissão e com `r02b-i1-logical-topology`): sem erros; sem avisos novos nas linhas alteradas (o aviso de código morto em `cas_or_classify_progress` do bin é pré-existente).

### Limitações

Não foi feito boot QEMU nem execução SMP/KVM; o `cld` do `vmexit_stub` e os clobbers não têm teste de runtime. A comparação de falhas é por nome de teste.
