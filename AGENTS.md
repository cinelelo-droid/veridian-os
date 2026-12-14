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

### Execução de 05/11/2026 — frentes publicadas e estado de aceitação

Registo histórico anterior à sessão de integração de 18/11/2026 abaixo;
os estados dessa sessão posterior prevalecem sobre os estados desta tabela.

Registo deste bloco de trabalho; **PR publicado não equivale a integração**.
À verificação final, os sete PRs estavam abertos, sem revisão GitHub; nenhum
foi fundido pelo agente. As relações de base preservam as linhas distintas:

| PR | Âmbito | Base / estado |
|---|---|---|
| [#901](https://github.com/cinelelo-droid/veridian-os/pull/901) | Inicialização válida de BootInfo | Solo, aberto para revisão |
| [#902](https://github.com/cinelelo-droid/veridian-os/pull/902) | Janela kernel completa + TCG reprodutível | #901, aberto para revisão |
| [#903](https://github.com/cinelelo-droid/veridian-os/pull/903) | Limites e reads completos de ficheiros UEFI | #902, aberto para revisão |
| [#905](https://github.com/cinelelo-droid/veridian-os/pull/905) | Scan de grants + KV Release/TCG 2/2 | #903, aberto para revisão |
| [#904](https://github.com/cinelelo-droid/veridian-os/pull/904) | Refresh IOPB após revoke | #903, draft: prova SMP pendente |
| [#906](https://github.com/cinelelo-droid/veridian-os/pull/906) | Registry rearma receive após reply falhada | #905, draft: receive fatal após 300 rearmes |
| [#907](https://github.com/cinelelo-droid/veridian-os/pull/907) | Ownership portado à Wave 1 | Wave 1, draft: boot e gates legados/ABI pendentes |

O draft #907 confirma a reserva real `0x1800000..0x8400000`, mas a comparação
TCG/512 MiB continua sem prompt antes/depois, com chains quebradas. O manifesto
ABI atual é idêntico; o replay global falha em 5/132 transições históricas,
e os gates legados não foram enfraquecidos. Ver o
[registo Wave no commit publicado](https://github.com/cinelelo-droid/veridian-os/blob/de1c1e333806f836f8a61944f8a77b3d05110baf/docs/validation/2026-11-05-wave-kernel-window.md).

`F-VL2-2` já tem correção Wave no commit
`9c2c9f327e115ad4d35f3c700481dc27811e4d75`, com 7 testes host dirigidos
aprovados neste bloco; não duplicar a implementação por causa do `OPEN`
histórico. A implementação não existe na baseline Solo.

Na primeira execução de CI do ramo Wave, `freeze-guard` e `abi-freeze`
falharam com `ABI_FREEZE_REPLAY_BASE` igual a 40 zeros (push de criação do
ramo), sem merge-base. Esse bloqueio confirmado nos logs é distinto das
5/132 transições do replay local. O workflow não foi alterado nem o guard
contornado; o draft #907 não tem CI certificado.

**Continuação prioritária:** fechar os gates do ramo concreto — boot/IPC na
Wave, receive prolongado no Solo e titular remoto/migração no IOPB. O timeout
debug/TCG permanece uma falha, distinta do KV Release aprovado; não há prova
SMP, KVM, hardware, alpha completa ou release. Reconfirmar CI e integração em
vez de transformar este registo datado em certificação permanente.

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
- [ ] `F-IRQ-11`: máscaras IOAPIC tardias após reap que podem atingir uma
  linha entretanto reassociada; verificar serialização e rebind/ACK.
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
- [ ] Tratar `F-BH2-3` juntamente com o achado canónico `A-BOOT-1-3`, pois o
  ledger o identifica como duplicado; manter uma única responsabilidade.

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

**Registry, 05/11/2026:** a recuperação de reply falhada da Native Alpha foi
adaptada no commit `90bd51e16e79b3aa190aaf8dd21447d99546ee42` (ramo
`hoplite/lepreon-d295756e--boot-ownership--boot-files--grant-scan--registry-recovery`).
O smoke KV passou, mas uma observação pós-KV registou 300 rearmes antes de
um receive fatal; **disponibilidade continua aberta**, implementação em draft.
Ver [evidência sem ocultar a falha](docs/validation/2026-11-05-registry-recovery.md).

**Revalidação do PR #906, 05/12/2026:** base `solo-integration` incorporada
por merge `630e6508f`, preservando esta versão canónica e os blocos históricos
únicos do PR. A recuperação classifica também os erros IPC tipados, sem
repetir indefinidamente um receive falhado. No checkpoint `c63dac1af`, host
completo e build Release passaram, e o smoke KV passou em TCG/512 MiB com
multiprocess inalterado. A observação pós-KV voltou a terminar o loop após
259 rearmes: **disponibilidade prolongada continua aberta**, PR em draft e
por integrar. Comandos e evidência atual em
[revisão do registry](docs/validation/2026-12-05-registry-review.md).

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
