# AGENTS.md — Leitura obrigatória e trabalho pendente do VeridianOS

**Todos os agentes devem ler este ficheiro integralmente antes de planear,
alterar, rever ou integrar trabalho neste repositório.** O pedido atual do
utilizador determina o âmbito da execução. Um pedido documental mantém esse
âmbito; esta lista não inicia desenvolvimento contínuo nem lança subagentes.

## Missão dos agentes

**Concluir o VeridianOS como um sistema operativo independente, estável,
seguro e utilizável no dia a dia, com userland e IA nativos.** Em pedidos de
desenvolvimento, as pendências deste ficheiro constituem o plano de trabalho
que os agentes devem executar, por prioridade e com resultados verificáveis:

1. Integrar e conciliar as implementações já existentes nos branches,
   snapshots e PRs, formando baselines coerentes e reproduzíveis.
2. Estabilizar boot, IPC, memória, scheduler/SMP e ciclo de vida de processos,
   fechando os bloqueios e regressões identificados.
3. Resolver as falhas de segurança e autoridade e demonstrar o isolamento
   de capacidades, serviços, IRQ e DMA/IOMMU.
4. Consolidar VFS/persistência, rede e os serviços nativos LLM/OCR, com
   contratos compatíveis, limites de recursos e percursos reais validados.
5. Completar a validação integrada, as campanhas de hardware aplicáveis,
   CI e releases reproduzíveis, com limitações e suporte demonstrados.

O marco intermédio é uma alpha nativa demonstrável: arranque até uma shell
utilizável, processos e serviços funcionais, fluxos E2E da entrega e uma
demonstração de IA no perfil declarado. A entrega final exige estabilidade
e repetibilidade do conjunto, além das demonstrações individuais.

Cada agente deve trabalhar na pendência atribuída de maior prioridade que
seja executável, respeitar dependências e isolamento de ficheiros, produzir
evidência e cumprir os critérios de conclusão. O orquestrador coordena as
frentes, revê as contribuições e integra o trabalho aprovado. Manter o
backlog atualizado para que o agente seguinte continue a partir de factos.

## 1. Como usar este ficheiro

Este é o backlog de entrada, verificado documentalmente em **31/10/2026**.
Regista pendências de integração, correção e validação. Antes de executar uma
tarefa, confirmar o estado no ramo escolhido, procurar trabalho já existente
e identificar a evidência que falta. Atualizar este ficheiro quando uma
pendência for efetivamente concluída ou reclassificada.

Estados usados: **por integrar**, **aberto na fonte**, **por validar** e
**condicionado ao ambiente**. Uma funcionalidade pode existir num ramo e ainda
estar por integrar ou validar noutro. Publicar um commit ou arquivar um ramo
preserva trabalho; a aceitação funcional exige a evidência correspondente.

### Referências do levantamento

| Linha | Commit consultado | Papel |
|---|---|---|
| `solo-integration` | `83a204d993316b330289aea43f24d5fcf5a89807` | Ramo predefinido e localização deste backlog. |
| `integration/native-alpha` | `be9d07cb693ccc5a4baa11d00f6313b115d3d305` | Integração Native Alpha. |
| `wave1/integration` | `c1c46da607a1bdfb5a3d015860be15412c201089` | Integração Wave 1, ledger de auditorias e trabalho Track U/G. |
| `wave1-integration` | mesmo commit Wave 1 acima | Nome também utilizado como base de PRs existentes. |

As três linhas principais têm histórias distintas. Confirmar a base de cada
tarefa e PR. Consultar o [guia dos branches](docs/branches/README.md), a
[lista de ramos mantidos](docs/branches/active.md), os
[PRs e suas dependências](docs/branches/pull-requests.md) e o
[trabalho local recuperado](docs/branches/recovered-work.md).

O levantamento encontrou **62 PRs abertos**, **90 ramos classificados como
pendentes de integração** e **10 referências de trabalho recuperado pendente**
(nove snapshots de alterações locais e uma versão divergente). São contagens
datadas: reconfirmá-las antes de repartir trabalho. A recuperação e organização
dos branches já foram executadas; usar o catálogo para localizar o código.

Se o checkout de outro ramo ainda não tiver este ficheiro, consultar a versão
atual do ramo predefinido: `git show origin/solo-integration:AGENTS.md`, após
atualizar essa referência remota. Manter o contexto ao trocar de worktree.

## 2. P0 — Pendências prioritárias

### BASE-01 — Fixar uma baseline de integração verificável

- [ ] Definir, para a tarefa concreta, qual linha de integração receberá o
  trabalho e quais funcionalidades devem estar presentes nessa baseline.
- [ ] Comparar os commits e correções das outras linhas antes de implementar
  novamente uma funcionalidade ou transportar um plano antigo.
- [ ] Registar o SHA de partida, a matriz de gates aplicável e os problemas
  preexistentes. Validar a combinação integrada, incluindo regressões das
  funcionalidades já presentes.

**Fecho:** baseline identificada por SHA, âmbito explícito e resultados
reproduzíveis dos gates exigidos para esse âmbito.

**Primeira frente (05/11/2026):** destino `solo-integration`, partida
`cb528d97a1648ce30521f2f763d418d82de4fc8b`; comparação das três linhas,
gates host e builds registados em
[BASE-01 / SEC-01 — BootInfo](docs/validation/2026-11-05-bootinfo.md).
Âmbito limitado a `F-BH2-7`; não certifica a integração de userland da Wave 1.

**Sessão de integração (18/11/2026):** a baseline `solo-integration` integrou
a stack de boot do ramo `hoplite/lepreon-d295756e` e o scan de grants do init:
F-BH2-7 via PR #901 (rebase, commits 70363cf/8590459), F-BH2-1/2/4 via
PR #902 (rebase, commits 27e522a/d5e60fe), F-BH2-6 via port direto do
PR #903 (commit 6416d921, delta fiel do head 6fbecd65) e o scan de grants
via PR #905 (squash, commit 73cbc1e1). O estado de mergeabilidade do GitHub
para o PR #903 permaneceu bloqueado após os merges rebase; o port direto
preservou o conteúdo verificado byte a byte. Os gates destes PRs foram
documentados pelos autores nos respetivos registos de validação e **não
foram re-executados** no ambiente do orquestrador (sem toolchain Rust/QEMU);
re-executar os gates no checkout antes de declarar a baseline certificada.
RUN-01, SEC-01 (F-GC-2, F-IRQ-11), F-BH2-5 e as observações de timeout
debug/registry do smoke continuam abertos. Ponto de situação dos ramos e
PRs frente à baseline (18/11/2026), com os drafts #904/#906/#907 realinhados
para solo-integration: [docs/branches/status-2026-11-18.md](docs/branches/status-2026-11-18.md).

**2.ª sessão de 18/11/2026 (desenvolvimento):** o PR #904 (F-GC-2) foi
retomado e rebased sobre a baseline integrada (mergeable; gates 950 host +
builds re-executados). Novos PRs: #908 (gates host/builds da baseline
re-executados pelo orquestrador — 948/0/19 + 19 doctests, dois builds
Finished; CI atual classificado como falha de infraestrutura de runner em
arranque, e a linha Solo mantém-se sem workflows), #909 contra a linha
Wave 1 (F-IRQ-11: correção de produção publicada em draft, espelho host
corrigido, harness focado 7/7; suite r01a Wave bloqueada por memcg ~4 GiB
com OOM SIGKILL, e #PF em `mm::init` por diagnosticar com QEMU) e #910
(F-BH2-5: `reclaim_bootloader_regions` no PMM com 3 testes host, suite
951/0/19; draft bloqueado até smoke TCG). Para o PR #907 recomenda-se port
direto auditável como no #903 em vez de rebase mecânico. Ver [ponto de
situação da 2.ª sessão](docs/branches/status-2026-11-18-session2.md).

**3.ª frente (18/11/2026, prosseguimento autónomo):** INT-01 recebeu a
primeira passagem documental dos 69 PRs abertos
([triagem](docs/branches/triage-2026-11-18-open-prs.md)): cadeia echo
(#2–#22) por raiz, 37 WAVE_LINE, 6 targets Solo; suplantados verificados
por ancestry contra `wave1/integration`: **#26, #29, #30, #31**
(fechar por registo); #24/#33 têm 2–3 patches únicos. O PR #912 abriu o
heal de `F-GC-1` na linha Wave 1 (emissão única de PENDING_AFTER_SET,
pins re-aimed, dedução do bloco duplicado do ledger AUDIT_FINDINGS que
deixava os pins de contagem vermelhos, emenda sec.8 + rebake do
manifesto ABI com freeze guard PASS). Descoberta preexistente: a feature
`r01b-runtime-ipc` não compila no tip Wave 1 (20 erros E0308/E0133 nos
call sites do trace, verificados contra a base sem o heal).

**4.ª sessão (23/11/2026, cinco subagentes):** branch
`feat/five-agent-system-refresh-2026-11-23`, partida
`8cbf93b780a727636dc5e2c29fdc61c4bae1ca94` (ponta remota mais recente após
fetch, descendente de `solo-integration`). Frentes concluídas: revogação live
F-GC-2 com recálculo também em `SYS_CNODE_MOVE`; comandos `uname`, `uptime`,
`clear` e `help <command>` na shell Ring 3; truncagem segura de sequências no
cache KV; recuperação PMM F-BH2-5 com clipping, coalescência e idempotência; e
gate host/CI reproduzível. Evidência e limitações em
`docs/validation/2026-11-23-*.md`. Gate final combinado aprovado: 960 testes
host + 19 doctests + 8 shell + 12 KV, e builds UEFI/kernel/init.

**Continuação de 23/11/2026 (20:14–22:14 UTC):** `ps` deixou de imprimir uma
lista estática e passou a usar `SYS_THREAD_SNAPSHOT` (50), um ABI versionado e
limitado a 32 entradas com TID, prioridade, estado e nome saneado. O gate
principal passou com 972 testes host + 19 doctests + 10 shell + 17 KV, e o init
release ligou; `.shell.text` usa 2/10 páginas e `.rodata` 8/64. A run 45244732982
do GitHub Actions falhou em 3 s, com zero passos e sem log, classificada como
infraestrutura de arranque. IRQ11 foi revalidado como não aplicável à linha
Solo; PMM-model e boot NX/aliases estão integrados. O COW do cache KV também
está integrado, com 17 testes e check bare-metal aprovados.

**Continuação de 23/11/2026 (21:06–22:14 UTC):** o commit `c13c147cc`
integra `history`, `SYS_PMM_STAT`/`pmem`, wrapper PowerShell, CI manual e
política ABI. O gate local passou com 981 testes host + 19 doctests + 11 shell +
3 histórico + 19 KV; o payload release mede 6.566 bytes (2/10 páginas) e
32.888 bytes (9/64). O modelo KV determinístico usa quatro sementes e 512
operações por política, sem encontrar defeito de produção. A auditoria do gate
fechou a deriva numérica da ABI, acrescentou o histórico ao gate e passou a
verificar o payload release. A run 45262672182 não arrancou por billing/spending
da conta, com zero passos e runner vazio; branch protection exige GitHub Pro ou
repositório público. W^X higher-half continua aberto: o menor caminho seguro
requer trailer de metadados ELF e remapeamento 4 KiB, não apenas alterar o
linker. A purga IPC usava um lote de oito e descartava timeouts adicionais;
agora usa `IpcTimeoutBatch<MAX_TIMERS>` (256), preserva a ordem e purga fora do
lock da queue. Testes host cobrem 9 e 256 entradas e overflow como falha
explícita de invariante. O
gate passou a impor `--test-threads=1`, contrato já documentado do pool ACPI
global, após reproduzir uma corrida golden-DMAR em execução paralela.

**Validação TCG de 23/11/2026:** o smoke em `1152035b8` parou após EFER.NXE
porque o bootloader executava a próxima instrução na identidade NX. O trampoline
RX de 4 KiB foi integrado em `30aad15a0`/`e1eb5a45a`; o commit de teste
`580521149` arrancou o kernel, validou BootInfo, executou PMM/VMM, carregou o
init Ring 3 e iniciou o scheduler. O gate completo passou com 981 testes host.
O marcador KV final falhou em `cross-root worker call failed (map share)`; o
bloqueio de autoridade `SYS_FRAME_MAP` cross-root é a próxima pendência runtime.
O run também registou `SYS_SEND: receiver slot 7 reused before delivery`, que
exige revisão separada da revalidação de filas IPC. A correção `cf6666bab`
aceitou a transição `SwitchingOut→BlockedOnReceive`; a repetição TCG passou
`frame cross-root share test OK` e removeu o aviso de slot reutilizado. O
marcador KV final ainda falhou, agora em `received fault but wrong vector`.
W^X higher-half continua parcial; TCG não prova SMP real, KVM ou hardware.
O mesmo gate canónico passou no Windows e no WSL2 Ubuntu com 981 testes host;
a execução Ubuntu expôs e corrigiu uma assunção de ordem do allocator no teste
de reclaim PMM, substituída pela invariante de intervalos/alinhamento.

### RUN-01 — Fechar os bloqueios de execução registados em Wave 1

**Estado:** aberto na fonte. No ledger Wave 1 consultado, tratar:

| ID | Pendência registada |
|---|---|
| `F-E2E-SOAK-2` | Bloqueio intermitente do boot antes do prompt na campanha de soak; distinguir paragem do scheduler/timer e bloqueio após VFS. |
| `F-E2E-SVC-4` | Entregas aparentes de IPC com comprimento zero durante os frames `SPAWN_OP_ARG` na porta de spawn. |
| `F-E2E-VFS-5` | Capacidades de serviços de processos criados resolvem intermitentemente para objetos que não são endpoints. |

- [ ] Reproduzir cada achado na baseline selecionada ou identificar e validar
  a correção já existente noutro ramo.
- [ ] Demonstrar boot até shell utilizável e os percursos spawn/exit/kill,
  IPC, leitura/escrita VFS e recuperação após esgotamento de recursos.
- [ ] Repetir as campanhas relevantes para medir intermitências; guardar
  comandos, SHA, perfil, marcadores e logs, incluindo falhas e timeouts.

**Fecho:** reprodução anterior identificada, correção ou disposição justificada
e campanha de regressão executada no commit integrado.

### SEC-01 — Resolver os achados de autoridade, IRQ e boot ainda abertos

**Estado:** aberto na fonte Wave 1; revalidar no código do ramo de destino.

- [ ] `F-GC-2`: revogação de IoPort e desativação efetiva da permissão IOPB
  quando a thread ainda está a executar.
  **Integrado em 23/11/2026** na branch
  `feat/five-agent-system-refresh-2026-11-23`: refresh local/remoto por CPU,
  ACK ordenado e recalculo em revoke e `SYS_CNODE_MOVE`; 954 testes host e
  checks freestanding passaram. A prova live SMP/QEMU/hardware continua pendente.
- [ ] `F-IRQ-11`: máscaras IOAPIC tardias após reap que podem atingir uma
  linha entretanto reassociada; verificar serialização e rebind/ACK.
  **23/11/2026:** revalidação na linha Solo concluiu que o achado Wave não é
  aplicável: não existem reap, eviction, drain ou rebind de `BOUND_INTERRUPTS`.
  Disposição e evidência em `docs/validation/2026-11-23-irq11-applicability.md`;
  o achado Wave continua aberto.
- [ ] `F-BH2-1`: reserva/ownership da extensão física mapeada para o kernel,
  incluindo a cauda além do comprimento do ficheiro.
  **Corrigido no ramo `hoplite/lepreon-d295756e--boot-ownership`; integrado
  em `solo-integration` via PR #902 (18/11/2026, commits 27e522a/d5e60fe)**:
  commit `18ac67d29c4bec6516d277ed50dc4d09ff66c1d5`, com gates host/Miri,
  realocação e recusa por falta de memória em QEMU/TCG no
  [registo de ownership](docs/validation/2026-11-05-kernel-window.md).
- [ ] `F-BH2-7`: inicialização de `BootInfo` antes de formar referências a
  campos com discriminantes e tags que exigem valores válidos.
  **Corrigido e validado no ramo `hoplite/lepreon-d295756e`; integrado em
  `solo-integration` via PR #901 (18/11/2026, commits 70363cf/8590459)**:
  commit `6edc38b93b1420edb0d33259a15b45d9918570d1`, com reprodução anterior,
  testes de regressão, Miri e builds no
  [registo de evidência](docs/validation/2026-11-05-bootinfo.md).

**Fecho:** mecanismos de autoridade/ownership demonstrados, testes de recusa e
falha relevantes e revisão das consequências de concorrência e recuperação.

## 3. P1 — Integração e restantes correções por concluir

### INT-01 — Rever e concluir o trabalho já existente

- [ ] Triar os 62 PRs abertos e os 90 ramos pendentes: identificar alterações
  já integradas, commits únicos, dependências entre PRs, conflitos e gates.
- [ ] Rever os nove snapshots abaixo e decidir por integração, adaptação ou
  substituição justificada por implementação já existente.
- [ ] Conciliar a versão divergente
  `recovery/2026-10-31/branches/windows-audit/solo-integration` com a linha
  correspondente, preservando os commits úteis.

Os snapshots continuam sob o prefixo `recovery/2026-10-31/worktree/`:

| Snapshot | O que falta fechar |
|---|---|
| `windows-aud055-lifetime` | Rever e integrar o trabalho LLM (`crates/veridian-llm`, cliente e modelos); validar referências numéricas, tokenização, quantização, limites de sessão e execução. Conciliar com `assistant`/`assist_engine` da Wave 1. |
| `windows-vision-ocr` | Rever e integrar visão/OCR, protocolos e serviço; validar corpus, entradas inválidas, limites de memória e isolamento IPC. |
| `windows-veridian-os-audit` | Rever o trabalho de rede e persistência/VFS, incluindo `crates/veridian-net` e D2; demonstrar os percursos de rede escolhidos e persistência após reinício. |
| `windows-dma-iommu-hardening` | Rever ownership, retenção de memória, invalidação, revoke e falhas de flush; demonstrar os percursos de erro e a recuperação. |
| `windows-lane10` | Rever alterações de scheduler/SMP e validar os cenários de concorrência, wakeup, migração e frames de syscall afetados. |
| `windows-lane11` | Rever carregamento ELF e alterações de syscall/IPC; validar recusa de ELF inválido, autoridades entregues e limpeza em falha/saída. |
| `windows-lane20` | Rever execução de programas pelo VFS e o ciclo de vida da sessão de serviço; validar spawn, execução e teardown. |
| `wsl-ext-ipc-e2e` | Rever e integrar a cobertura IPC externa E2E, payloads e runner; executar os cenários válidos e de recusa no perfil declarado. |
| `wsl-veridian-r02bi3af0-grok` | Comparar o trabalho antigo de temporização ACPI/HPET com as correções posteriores; transportar apenas diferenças úteis e demonstradas. |

Os links para todos estes ramos estão no
[índice de trabalho recuperado](docs/branches/recovered-work.md). O nome da
pasta de origem não certifica o estado funcional do conteúdo.

### BOOT-02 — Completar a fila de boot/handoff

- [ ] Revalidar `F-BH2-2`, `F-BH2-4`, `F-BH2-5` e `F-BH2-6`: relocação e
  reservas físicas, rollback de páginas já reclamadas, memória recuperável
  do bootloader e limites para tamanhos vindos de metadados de ficheiros.
  **05/11/2026:** no ramo `hoplite/lepreon-d295756e--boot-ownership`, o commit
  `18ac67d29c4bec6516d277ed50dc4d09ff66c1d5` corrige a reserva com base
  realocada (`F-BH2-2`) e evita reclamações parciais por candidato
  (`F-BH2-4`) através de alocação contígua única. Ver
  [evidência e limitações](docs/validation/2026-11-05-kernel-window.md).
  Não altera a disposição destes IDs na Wave 1; `F-BH2-5` continua aberto.
  Integrado em `solo-integration` via PR #902 (18/11/2026).
  `F-BH2-6` foi corrigido no ramo
  `hoplite/lepreon-d295756e--boot-ownership--boot-files`; integrado em
  solo-integration via port direto do PR #903 (18/11/2026), correção
  `5c940a1ec8a514a74d2e70f24797e4b60b1c506f`: caps antes de alocar,
  reads completos e recusa de kernels vazios/oversized em QEMU. Ver
  [evidência e perfil](docs/validation/2026-11-05-boot-files.md).
  **23/11/2026:** F-BH2-5 foi integrado nesta branch com reclaim one-shot,
  exclusão de todas as classes não recuperáveis, reservas do bootloader,
  coalescência, aritmética verificada e self-test pós-reclaim; 6 testes host
  passaram. A prova de boot QEMU/TCG/hardware continua pendente.
  **Modelo determinístico:** 516 casos detetaram e corrigiram dupla contagem/
  dupla ligação de descritores `Usable` sobrepostos; a init agora coalesce a
  união antes do clipping. 15 testes PMM focados passaram.
- [ ] Tratar `F-BH2-3` juntamente com o achado canónico `A-BOOT-1-3`, pois o
  ledger o identifica como duplicado; manter uma única responsabilidade.
  **23/11/2026:** endurecimento parcial integrado: CPUID/EFER.NXE fail-closed,
  identity data NX, remoção do alias identity da janela após o direct map e
  remoção do alias higher-half extra. O handoff usa um trampoline RX de 4 KiB e
  foi validado em TCG até Ring 3. A imagem higher-half mista continua RWX; o
  fecho requer metadados de secções no handoff e remapeamento 4 KiB.

### VCPU-01 / TRACE-01 — Restantes achados abertos na fonte

- [ ] `F-VL2-2`: revalidar o consumo do destino de injeção pendente nas
  diferentes classes de commit de `Vm::inject_interrupt`.
- [ ] `F-GC-1`: resolver o evento de trace `PENDING_AFTER_SET` duplicado e
  confirmar que a telemetria corresponde aos eventos reais.
- [ ] Reconciliar duplicados do ledger antes de distribuir correções. No SHA
  Wave 1 consultado existem **18 linhas com estado final `OPEN`, correspondendo
  a 14 IDs únicos**; isso não representa 18 defeitos diferentes.

Fonte dos IDs: [ledger de auditorias no commit Wave 1 consultado](https://github.com/cinelelo-droid/veridian-os/blob/c1c46da607a1bdfb5a3d015860be15412c201089/docs/tracku/AUDIT_FINDINGS.md).
Os achados acima são pendências nessa fonte; confirmar a disposição mais recente
e a presença da correção no ramo escolhido antes de editar.

## 4. VAL-01 — Validação integrada, CI e release

- [ ] Inventariar e reproduzir os gates atuais por linha: testes host,
  checks de ABI, builds dos perfis relevantes e execução QEMU/TCG ou KVM.
- [ ] Separar falhas reais, pins deliberadamente expected-red, falhas de
  infraestrutura, flakiness e verificações documentais desatualizadas.
  Cada falha mantida deve ter causa, âmbito e acompanhamento explícitos.
- [ ] Confirmar o estado atual do CI e resolver bloqueios reais. Notas antigas
  de billing/infraestrutura em PRs não comprovam o estado presente do CI.
- [ ] Revalidar packaging/release com os inputs fixados, manifesto e
  reconstrução verificável na baseline selecionada; atualizar instruções e
  limitações de acordo com o artefacto efetivamente produzido.

Pontos de entrada existentes, a consultar no ramo que os contém:

- Native Alpha: `tools/ci-boot-smoke.ps1` e
  `kernel/tests/r01a-host/Cargo.toml`.
- Wave 1: `tools/run-userland-tcg.sh`, `tools/check-abi-freeze.sh`,
  `tools/release.sh` e `docs/QUICKSTART.md`.

Este levantamento é documental: os gates acima não foram executados para
certificar novamente essas baselines. Um log antigo deve conservar o SHA,
backend, perfil e limites que realmente demonstra.

**Campanha Solo de 05/11/2026:** o ramo
`hoplite/lepreon-d295756e--boot-ownership--boot-files--grant-scan`, commit
`2bd7f9ae4cd6745a8a723696ed4b58c4f602ba91`, passou o smoke KV nativo em
Release/TCG com multiprocess ativo e 512 MiB (2/2). O timeout debug e o erro
de disponibilidade do registry continuam abertos; não é fecho do RUN-01
Wave nem certificação de SMP/IA completa. Ver
[gates e classificação](docs/validation/2026-11-05-grant-scan.md). Integrado em
`solo-integration` via PR #905 (squash `73cbc1e1`, 18/11/2026).

**Sessão de 23/11/2026:** `tools/validate-host.sh` e
`.github/workflows/host.yml` fornecem um gate host/build reproduzível para a
linha Solo, incluindo os testes novos da shell e do cache KV. Passagem local
final: 960 testes host + 19 doctests + 8 shell + 12 KV, e builds UEFI/kernel/init.
A execução Ubuntu do GitHub Actions e a seleção do check como obrigatório em
branch protection continuam pendentes. A run 45244732982 falhou em 3 s com
zero passos, runner vazio e log indisponível: falha de arranque de
infraestrutura, não falha dos gates locais.

## 5. HW-01 / LDD-01 / AI-01 — Validação e evolução condicionadas

- [ ] Completar as campanhas KVM/hardware que permanecem condicionadas ao
  ambiente: multi-AP/I.3B, concorrência e TLB, execução de guests AMD/Intel,
  IRQ e isolamento IOMMU nos perfis efetivamente abrangidos.
- [ ] Validar o LDD/VMM de produção, o daemon/bridge e a simetria de providers
  quando o respetivo ambiente e âmbito estiverem disponíveis; conservar os
  gates de conformidade antes de substituir um provider.
- [ ] Consolidar a entrega IA/visão pretendida a partir das implementações
  existentes, com contratos de serviço compatíveis, orçamentos de CPU/RAM,
  isolamento entre sessões e medições dos modelos e perfis escolhidos.
  **23/11/2026:** `MultiSeqKvCache::truncate_sequence` e o adapter Ring 3
  permitem rollback de prefixos com libertação correta de blocos e isolamento
  de forks; 12 testes host e check `x86_64-unknown-none` passaram. COW automático
  integrado em 23/11: blocos partilhados são copiados antes da escrita, com
  atomicidade em exaustão; 17 testes do crate passaram. Validação bare-metal
  continua pendente.
- [ ] Manter explicitamente separadas evidência emulada, KVM e hardware real.
  Promover suporte apenas com a campanha e os critérios correspondentes.

Consultar a [fronteira 1.0 e os itens gated/deferred da Wave 1](https://github.com/cinelelo-droid/veridian-os/blob/c1c46da607a1bdfb5a3d015860be15412c201089/docs/ring0/R0_14_BOUNDARY_1.0.md).
Itens recusados por arquitetura ou deliberadamente fora de âmbito não passam
a implementação obrigatória por aparecerem num plano antigo.

## 6. Arquitetura e documentação que os agentes têm de respeitar

- Ler as decisões ratificadas aplicáveis ao ramo de trabalho. Começar por
  [ARCH-DECISION-2](kernel/docs/ARCH-DECISION-2.md) e verificar as decisões
  posteriores que refinam o âmbito.
- Preservar `INV-SYM`: drivers nativos e driver-domain usam a interface de
  capacidades do broker para MMIO, IRQ e DMA; respeitar `CRIT-DECAY` e a
  conformidade exigida na troca de providers.
- Preservar `INV-POSIX`: compatibilidade POSIX em user space. Validar o
  subconjunto de direitos na declaração do manifesto (F-16).
- Na Wave 1, consultar também o [charter de userland nativo](https://github.com/cinelelo-droid/veridian-os/blob/c1c46da607a1bdfb5a3d015860be15412c201089/kernel/docs/ARCH-DECISION-5-NATIVE-USERLAND.md): o destino é um OS utilizável com boot e userland nativos; Linux é a ponte de adoção/compatibilidade prevista nas decisões.
- Confirmar o estado de ABI no ramo de destino, incluindo
  `docs/ring0/ABI_POLICY.md` e os registos/manifestos de freeze que existirem
  nesse ramo.
- `PLAN.md` no ramo predefinido é um plano histórico de hardening SWE-17.
  `RING0_ROADMAP.md`, planos de fases e surveys contêm cabeçalhos antigos
  seguidos de atualizações. Ler as disposições posteriores e o código.
  Em particular, o survey inicial de IA não substitui o ledger Track G nem
  o trabalho posterior já existente em `assistant`/`assist_engine` e nos
  snapshots LLM/OCR.

## 7. Distribuição para pedidos de desenvolvimento com nove frentes

Quando a execução solicitada usar nove frentes, repartir as pendências com
donos e ficheiros distintos. Esta tabela é um mapa de trabalho, não um registo
de agentes que já estejam em execução. O orquestrador supervisiona, revê e
coordena a integração das contribuições dessas nove frentes.

| Frente | Responsabilidade inicial |
|---|---|
| 1 | Kernel, arquitetura, baseline, boot e handoff. |
| 2 | Gestão de memória, recursos e desempenho. |
| 3 | Scheduler, SMP, IPC e ciclo de vida de processos. |
| 4 | Drivers, IRQ, DMA/IOMMU e virtualização. |
| 5 | VFS, persistência e execução de programas. |
| 6 | Capabilities, revogação, fronteiras de autoridade e isolamento. |
| 7 | Rede e serviços nativos IA/OCR, redistribuídos conforme a prioridade. |
| 8 | Builds, CI, packaging e release. |
| 9 | Regressão, E2E, soak e matriz de evidência. |

Detetar o ambiente, as ferramentas e os limites reais; o cenário Docker/Devin
de um texto de orquestração não descreve automaticamente cada checkout.
Coordenar builds pesados, manter worktrees isolados e atribuir a integração
ao responsável designado. Registar tarefas, dependências, progresso e provas
de execução efetiva sem inventar concorrência ou resultados.

## 8. Critério para fechar uma pendência

Só marcar uma pendência como concluída quando constarem:

1. Ramo de destino e commit que contém a alteração ou disposição aceite.
2. Problema/requisito e reprodução, teste de regressão ou evidência aplicável.
3. Comandos e resultados relevantes, com perfil, backend e limitações.
4. Revisão de compatibilidade, autoridade, recursos e trabalho concorrente.
5. Integração efetiva e atualização dos registos de estado afetados.

Quando faltar o ambiente, o item permanece condicionado e identifica a prova
em falta. Quando já existir uma solução, apontar para o commit e validar a sua
presença na baseline, em vez de abrir uma implementação duplicada.
