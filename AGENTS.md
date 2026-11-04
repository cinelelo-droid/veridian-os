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

Este backlog parte do levantamento documental de **31/10/2026**, com mapa de
entrada atualizado em **02/11/2026**. Os progressos abaixo conservam as datas
e os SHAs das respetivas verificações. Regista pendências de integração,
correção e validação. Antes de executar uma
tarefa, confirmar o estado no ramo escolhido, procurar trabalho já existente
e identificar a evidência que falta. Atualizar este ficheiro quando uma
pendência for efetivamente concluída ou reclassificada.

Estados usados: **por integrar**, **aberto na fonte**, **por validar** e
**condicionado ao ambiente**. Uma funcionalidade pode existir num ramo e ainda
estar por integrar ou validar noutro. Publicar um commit ou arquivar um ramo
preserva trabalho; a aceitação funcional exige a evidência correspondente.

### Referências atualizadas em 02/11/2026

| Linha | Commit consultado | Papel |
|---|---|---|
| `solo-integration` | `cb528d97a1648ce30521f2f763d418d82de4fc8b` | Ramo predefinido; a cadeia recente abaixo ainda está por integrar. |
| `integration/native-alpha` | `be9d07cb693ccc5a4baa11d00f6313b115d3d305` | Integração Native Alpha. |
| `wave1/integration` | `c1c46da607a1bdfb5a3d015860be15412c201089` | Integração Wave 1, ledger de auditorias e trabalho Track U/G. |
| `wave1-integration` | mesmo commit Wave 1 acima | Nome também utilizado como base de PRs existentes. |

As três linhas principais têm histórias distintas. Confirmar a base de cada
tarefa e PR. Consultar o [guia dos branches](docs/branches/README.md), a
[lista de ramos mantidos](docs/branches/active.md), os
[PRs e suas dependências](docs/branches/pull-requests.md) e o
[trabalho local recuperado](docs/branches/recovered-work.md).

O levantamento inicial consultou solo em `83a204d993`; a tabela acima resulta
de um novo fetch. A [cadeia cumulativa de solo](docs/branches/solo-handoff.md)
identifica oito entregas publicadas, os seus SHAs e gates, até
`docs/sec01-irq11-applicability` em `daa0382653`. Essa ponta contém 29 commits
além de `solo-integration`; as oito frentes são dependentes entre si. A próxima
integração deve rever o conjunto e validar o SHA final, sem reaplicar cada
ponta como se fosse uma alteração independente.

O levantamento encontrou **62 PRs abertos**, **90 ramos classificados como
pendentes de integração** e **10 referências de trabalho recuperado pendente**
(nove snapshots de alterações locais e uma versão divergente). São contagens
datadas de 31/10: reconfirmá-las antes de repartir trabalho. O suplemento de
02/11 cobre apenas a cadeia de oito entregas, sem recontagem global de PRs
ou branches. A recuperação e organização
dos branches já foram executadas; usar o catálogo para localizar o código.

Se o checkout de outro ramo ainda não tiver este ficheiro, consultar a versão
atual do ramo predefinido: `git show origin/solo-integration:AGENTS.md`, após
atualizar essa referência remota. Manter o contexto ao trocar de worktree.
Para trabalho na cadeia cumulativa, conservar também o contexto da sua ponta:
o AGENTS.md do destino ainda não contém esses progressos por integrar.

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

**Progresso BASE-01 em 31/10/2026:** a frente
`feat/base-01-verified-baseline` parte de
`cb528d97a1648ce30521f2f763d418d82de4fc8b`, com destino a `solo-integration`.
O recorte de kernel/componentes passou 944 testes host, 19 testes de
documentação, 271 testes de biblioteca de componentes, 453 de integração,
seis builds release de kernel e três ciclos TCG smp1 de criação/saída do
componente A3. Os testes ignorados e os limites deste recorte estão registados.

A comparação confirmou oito colisões nas atribuições de syscall 70–77 entre
Native Alpha e Wave 1. **Por conciliar:** escolher o contrato e o percurso de
migração antes de transportar binários ou dispatchers entre essas linhas.
Os resultados, SHAs de execução, comandos, falhas de tooling conservadas e
checksums constam de [BASE-01](docs/baselines/BASE-01.md) e do seu
[manifesto de evidências](kernel/logs/solo-integration/base01/manifest.json).

Os critérios acima continuam abertos até à integração efetiva e validação
da combinação pretendida. Este recorte não fecha RUN-01, SEC-01 nem a
integração Native Alpha, e não demonstra shell, VFS E2E, KVM ou hardware.

**Handoff BASE-01 em 02/11/2026:** foram confirmadas as dependências das oito
entregas recentes e reverificados os seus arquivos nos respetivos SHAs de
entrega, em checkouts isolados: oito verificadores passaram. Não foram
reexecutados builds, testes host ou guests. A campanha completa mais recente
continua a ser a fonte `df5b86e5ce`, descrita no progresso Ring 3 abaixo.
Os resultados de baselines sucessivas não se somam como testes independentes.

**Estado: por integrar.** O [handoff](docs/branches/solo-handoff.md) e o seu
[recibo](docs/branches/evidence/solo-handoff/handoff.json) fixam a ordem,
29 commits, 12 referências consultadas e a matriz da próxima integração.
Os verificadores históricos devem correr nos SHAs de entrega correspondentes;
a passagem dos arquivos não substitui os gates da combinação integrada.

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
  linha entretanto reassociada na Wave 1; verificar serialização e rebind/ACK.
  O reaper deste achado não existe nas fontes solo/Native Alpha consultadas;
  aplicar a correção na implementação correspondente, sem inferir segurança
  global pela ausência desse percurso noutra baseline.
- [ ] `F-BH2-1`: reserva/ownership da extensão física mapeada para o kernel,
  incluindo a cauda além do comprimento do ficheiro.
- [ ] `F-BH2-7`: inicialização de `BootInfo` antes de formar referências a
  campos com discriminantes e tags que exigem valores válidos.

**Fecho:** mecanismos de autoridade/ownership demonstrados, testes de recusa e
falha relevantes e revisão das consequências de concorrência e recuperação.

**Progresso F-BH2-7 em 01/11/2026:** a frente
`fix/sec01-bootinfo-initialization`, baseada em `6e4619a86`, corrigiu e validou
o produtor de `BootInfo` de solo no commit
`ec7b858d8cda73f327f56afada80c4c19be53476`. O armazenamento é tratado como
`MaybeUninit` até receber um valor tipado completo, antes da primeira referência
a `BootInfo`. Os campos, discriminantes e layout do handoff permanecem iguais.

A regressão estrutural falhou antes da correção; seis testes novos passaram,
incluindo memória suja e canários. A campanha passou 950 testes host, 19 de
documentação, 271/453 de componentes, seis builds de kernel, bootloader/init e
três arranques TCG smp1 A3. As exclusões anteriores foram conservadas. Só o
executável UEFI mudou na imagem; kernel, init e initramfs mantiveram os bytes.
Os comandos, fontes, falha anterior e resultados estão em
[SEC-01 BootInfo](docs/baselines/SEC-01-BOOTINFO.md) e no
[manifesto de evidências](kernel/logs/solo-integration/sec01-bootinfo/manifest.json).

**Estado: por integrar.** A aceitação em `solo-integration` e a adaptação às
outras linhas continuam pendentes. Não se fecha a disposição Wave 1 nem os
restantes itens SEC-01/RUN-01; esta campanha não demonstra KVM/hardware.

**Progresso F-BH2-1/F-BH2-2 em 01/11/2026:** a frente
`fix/sec01-kernel-memory-ownership` parte de `99f2ad5e0`, com destino a
`solo-integration`. A fonte validada em `a7e16af58` reclama ao firmware uma
janela física completa de 64 MiB antes da primeira cópia. O linker recusa
imagens cuja extensão em memória, incluindo BSS, exceda essa janela. Se a
posição preferida estiver ocupada, uma alocação contígua abaixo de 4 GiB fornece
uma base alinhada; a margem de alinhamento também fica reservada. Não há
reclamação página a página nem candidato parcialmente reclamado nesta adaptação.

O PMM recebe a base física real, exige uma reserva explícita para a janela
inteira e verifica as suas listas livres. O kernel verifica as traduções das
32 folhas da janela e a ausência de mapeamento no primeiro byte seguinte.
O layout de BootInfo, os tamanhos dos ficheiros e a ABI de syscalls permanecem
iguais; kernel e bootloader são entregues em conjunto.

A regressão estrutural falhou na fonte anterior; 12 testes novos passaram,
incluindo recusa de reserva apenas do ficheiro e exclusão de toda a janela pelo
PMM de produção. Passaram 972 testes host, 19 de documentação, 271/453 de
componentes, seis perfis de kernel, bootloader/init e três arranques TCG smp1 A3
com relocação real. O linker recusou uma imagem de teste excessiva; com 96 MiB
de RAM, o firmware recusou a janela e o bootloader parou antes da cópia. As duas
recusas reais de ficheiros excessivos de F-BH2-6 também passaram nesta imagem.
Os 19 testes unitários e o exemplo de documentação ignorados mantêm-se.

**Estado: por integrar.** A janela de 64 MiB e até 2 MiB menos uma página de
alinhamento ficam indisponíveis até ao fim da execução, incluindo a margem não
usada. Esta política exige memória contígua e não demonstra recuperação de
BOOT_SERVICES, W^X, shell, SMP, KVM ou hardware. Resultados e limites em
[SEC-01 Kernel Memory](docs/baselines/SEC-01-KERNEL-MEMORY.md) e no
[manifesto](kernel/logs/solo-integration/sec01-kernel-memory/manifest.json).
As disposições das outras linhas e os restantes bloqueios continuam abertos.

**Progresso local F-GC-2 em 01/11/2026:** a frente
`fix/sec01-local-ioport-revocation`, baseada em `a88f6200c`, acrescenta o commit
do bitmap IOPB da CPU atual ao fim da recomputação de permissões. A atualização
mantém o TCB bloqueado e exclui o agendamento local durante a reconstrução;
sem TCB atual, bloqueia todas as portas. O context switch usa o mesmo renderer,
que começa por negar todas as portas e preserva a convenção existente dos
quatro intervalos. A ABI de syscalls e o layout da TSS mantêm-se.

O witness nativo usa o corpo anterior de `recompute_ioport_ranges`, com teste
instrumentado na TSS selecionada por TR/GDTR: depois da revogação real, o bitmap
retinha as permissões e a verificação parou o kernel. Na fonte corrigida, nove
testes novos passaram; a campanha em `0a45a90a3` passou 981 testes host, 19 de
documentação, 271/453 de componentes, seis builds de kernel, bootloader/init e
três arranques TCG smp1 A3. Nos três, os 65 536 bits ficaram negados com o mesmo
contador de context switches antes e depois. O teste usa um grant semeado no
TCB de boot, revogação de capacidade real e inspeção da TSS; não executa IN/OUT
em Ring 3. Os testes ignorados anteriores mantêm os mesmos nomes.

**Estado: por integrar; F-GC-2 continua aberto para SMP.** Falta linearizar
grant/revoke/dispatch e demonstrar o desarme de vítimas ativas noutras CPUs,
com confirmação e identidades de TCB/CSpace válidas durante a operação. Não se
declara concluído esse protocolo nem a concorrência do sweep em três fases.
O erro de cache da primeira campanha, a reprodução anterior, a reconstrução
isolada e os limites estão em
[SEC-01 Local IOPB](docs/baselines/SEC-01-LOCAL-IOPB.md) e no
[manifesto](kernel/logs/solo-integration/sec01-local-ioport/manifest.json).

**Progresso Ring 3 F-GC-2 em 01/11/2026:** a frente
`test/sec01-ring3-ioport-revocation`, baseada em `3ef376e4e`, acrescenta um
perfil opt-in de init para observar a revogação local numa instrução IN real.
O worker tem CSpace própria e apenas a porta `0x80`; partilha a VSpace com o
controlador. Na fonte `df5b86e5c`, três ciclos TCG smp1 confirmaram IN permitido,
self revoke, #GP no RIP exato, fault IPC/snapshot concordantes, nova concessão,
recuperação por fault reply, eliminação do worker e revogação dos grants de teste.
As amostras do contador de context switches recusam trocas que pudessem ocultar
o defeito. O mesmo init com o corpo histórico de recompute reproduziu IN a
regressar após revoke, num worktree e target isolados.

Passaram nove testes novos do oráculo, oito do verificador de logs, 990 testes
host, 19 de documentação, 271/453 de componentes, seis builds de kernel,
bootloader/init e três arranques normais A3. Os seis ELFs normais de kernel
coincidem com a entrega VAL-01 anterior. Os 19 testes unitários e o exemplo de
documentação ignorados mantêm-se. A falha inicial do runner antes de QEMU foi
preservada e a campanha completa repetida após a sua correção. Fontes, comandos,
logs, controlo histórico e snapshots constam de
[SEC-01 Ring 3 IOPB](docs/baselines/SEC-01-RING3-IOPB.md) e do
[manifesto](kernel/logs/solo-integration/sec01-ring3-ioport/manifest.json).

**Estado: por integrar; F-GC-2 continua aberto para SMP.** A lacuna de execução
IN em Ring 3 está validada no BSP. Esta frente não altera o kernel de produção
nem demonstra linearização grant/revoke/dispatch, desarme de vítimas remotas,
concorrência do sweep, conservação completa dos objetos do perfil de teste,
KVM/hardware ou a disposição do achado nas outras linhas.

**Reclassificação documental F-IRQ-11 em 01/11/2026:** após atualizar as
referências remotas, o reap/drain e os cinco pontos tardios foram confirmados
na Wave 1 `c1c46da607`; os quatro helpers canónicos não existem em `kernel/src`
de solo `cb528d97a1`, da cadeia local `2a974c4c3` ou de Native Alpha `be9d07cb6`.
A correção deve ser feita na linha que contém esse mecanismo. A ausência em
solo não fecha o achado Wave 1 nem demonstra o isolamento IRQ de solo.

Os quatro callers já contêm o guard de F-E2E-SVC-2, mas o consult liberta
`BOUND_INTERRUPTS` antes do mask. Permanece a janela consult livre → rebind →
ACK/unmask → mask tardio. O `if evicted` do drain não cobre essa janela;
o claim-unbind conserva a exclusão CAP do caller e mantém a sua disposição
separada. O modelo herdado foi reexecutado, mas não inclui o guard atual;
um modelo manual focado verificou os seis interleavings/controlos relevantes.
São evidência documental/model-only, sem execução de kernel, TCG ou SMP.

**Estado: aberto na fonte Wave 1; nenhuma correção de produção nesta revisão.**
Os SHAs, pontos atuais, modelos, comandos e critérios da futura correção estão
em [SEC-01 IRQ-11 Scope](docs/baselines/SEC-01-IRQ11-SCOPE.md) e no
[recibo de revisão](docs/baselines/evidence/sec01-irq11/review.json).
Não transportar o reaper nem binários Wave 1 para solo sem a conciliação de
ABI e validação da integração previstas em BASE-01.

**Implementação F-IRQ-11 publicada em 02/11/2026:** a frente
`fix/sec01-irq11-mask-serialization`, baseada em Wave 1 `c1c46da607`, foi
publicada em `ae99cfb072e0262947b9cb9edd9bcf3b1a45c6e1`. A entrega cumulativa
`fix/boot02-lapic-registration-order`, em
`3fbbfe4d3348b01b87402e298b22f7a97f9bb776`, inclui esta correção, a segunda
implementação de boot descrita em BOOT-02, os ajustes dos observadores e as
evidências. O destino é `wave1/integration`; não reaplicar o primeiro ramo
por cima da entrega cumulativa nem transportar os binários para solo.

Os quatro callers e o drain passaram a delegar num commit que mantém
BOUND_INTERRUPTS desde o consult até à escrita IOAPIC, com interrupções locais
excluídas. Um harness focado compila diretamente a função de produção com
spin::Mutex: sete testes passaram, incluindo rebind/ACK com duas threads,
binding sobrevivente partilhado e erro do backend. Um mutante que liberta o
guard antes do efeito foi recusado por dois testes; é um controlo por mutação,
não uma execução do kernel histórico. O freeze exigiu e recebeu uma emenda
record-class para os corpos observados; o gate passou, sem novos números ou
formatos de syscall. A campanha final compilou kernel normal, perfil de
diagnóstico IRQ, perfil de topologia lógica e o UEFI correspondente, com
targets privados e proveniência dos quatro outputs primários.

Após a correção da ordem de boot, três ciclos TCG smp1/256 MiB confirmaram
por leitura da IOAPIC que a linha sem binding fica mascarada, uma fixture de
rebind permanece desmascarada e o RTE original é reposto. O perfil chega ao
diagnóstico depois da inicialização normal de memória, CAP, scheduler e
interrupções, e para antes do loader de userland. A fixture não é uma sessão
Ring 3 de BIND/ACK; não houve injeção/entrega IRQ nem interleavings SMP nativos.

Onze testes originais de registos/guards passaram numa extração focada: os
dados históricos usam o commit imutável `55b91a5e91`, enquanto os dois guards
armados continuam a ler a fonte atual. Isto não executa toda a crate r01a.
A tentativa da suite completa terminou com falta de espaço na compilação,
antes dos testes; não existe aprovação dessa suite.

O ambiente foi recuperado e os hashes confirmados. O arquivo publicado
conserva 64 artefactos, incluindo as recusas iniciais de freeze/compilação,
a falha de recursos, os pins anteriores e o #PF anterior à correção de boot.
O verificador da entrega passou a partir dos snapshots e recibos arquivados.
A fonte compilada é `29687e034ca3b8f630be9f732119004ee36ad935`; os observadores
foram reconciliados em `4320a6a523aba3212b713c33238eede19df57b1c`.
Comandos, hashes, resultados e limites constam do
[relatório das duas implementações](https://github.com/cinelelo-droid/veridian-os/blob/3fbbfe4d3348b01b87402e298b22f7a97f9bb776/docs/tracku/SEC01_IRQ11_AND_BOOT_ORDER.md)
e do [manifesto de evidências](https://github.com/cinelelo-droid/veridian-os/blob/3fbbfe4d3348b01b87402e298b22f7a97f9bb776/kernel/logs/sec01-irq11-boot-order/manifest.json).

**Estado: por integrar; F-IRQ-11 global continua aberto.** Faltam a suite
relevante completa, entrega IRQ e concorrência SMP nativas, além dos gates
da combinação integrada. O teste com duas threads é host, não uma campanha
SMP de kernel. Os restantes itens SEC-01/RUN-01 continuam pendentes.

**Quatro implementações SEC-01/BOOT-02/TRACE-01 em 04/11/2026:** após novo
fetch, as três referências de integração mantinham os SHAs da tabela inicial.
A frente `fix/agents-four-boot-trace` parte da entrega IRQ/LAPIC `3fbbfe4d33`
e publica o conjunto cumulativo em
`059350a4dd5b929115fa9db127da357287ca81b9`, com destino a `wave1/integration`.
A fonte compilada e executada é `c41c89250c757ded4369b979ceaeccc45cd96ed0`.
Não aplicar os antecessores como patches independentes nem transportar os
binários desta linha para solo/Native Alpha sem conciliar os seus contratos.

1. **F-BH2-7:** o produtor Wave 1 usa `MaybeUninit<BootInfo>` e inicialização
   tipada completa antes da primeira referência a BootInfo. Adapta a solução
   já existente em solo; preserva tamanho, alinhamento e offsets do handoff.
2. **F-BH2-6:** limites por imagem de 32 MiB para kernel/initrd e 64 MiB para
   initramfs, conversão verificada, reserva falível e leitura até completar
   os bytes anunciados. Só NotFound permite ausência opcional. Preserva a
   pesquisa em todos os volumes SFS, sem aceitar ficheiros presentes inválidos.
3. **F-BH2-4:** uma tentativa de depósito recusada liberta apenas as páginas
   que conseguiu reclamar, antes de tentar outro candidato; preserva a página
   estrangeira e o sufixo não tocado. Erro no rollback interrompe o boot.
4. **F-GC-1:** remove a emissão duplicada de PENDING_AFTER_SET em SYS_SEND.
   Corrige também 19 chamadas de trace que passavam Capability por valor onde
   a assinatura existente exige referência, permitindo compilar o perfil IPC.

Passaram 23 testes focados novos/adaptados, dois testes originais guestctl
num wrapper limitado e os oito testes IRQ/ordem BSP anteriores. Os quatro
witnesses estruturais falham na base e passam depois; um mutante sem rollback
é recusado por três testes. O gate de ABI/proveniência passou com dois registos
record-class, sem alterar campos de boot, números, erros ou wire de syscall.
Compilaram três perfis de kernel e dois UEFI, com cinco outputs primários
fresh=false em target privado e snapshots fixados.

Passaram dez casos TCG smp1/256 MiB: três arranques normais até ao diagnóstico
IOAPIC; três com rollback confirmado no alocador UEFI real; um com kernel só
no segundo volume; e três recusas reais por tamanho excessivo de kernel,
initrd e initramfs antes da entrada no kernel. Os casos positivos validam
BootInfo e param no diagnóstico, antes do loader de userland. O rollback usa
uma fixture controlada de contenção, limpa antes do carregamento normal.

O arquivo conserva 89 artefactos, incluindo a falha inicial do perfil de
trace e a fixture host herdada com stride inválido; esta foi corrigida sem
relaxar o validador Wave. O verificador passou a partir do arquivo. Ver o
[relatório das quatro implementações](https://github.com/cinelelo-droid/veridian-os/blob/059350a4dd5b929115fa9db127da357287ca81b9/docs/tracku/AGENTS_FOUR_BOOT_TRACE.md)
e o [manifesto](https://github.com/cinelelo-droid/veridian-os/blob/059350a4dd5b929115fa9db127da357287ca81b9/kernel/logs/agents-four-boot-trace/manifest.json).

**Estado: por integrar.** Não se executou a suite histórica r01a completa nem
uma sessão IPC Ring 3; o trace tem cobertura estrutural e build com a feature
ativa. Boot completo, SMP, KVM/hardware e gates da combinação integrada
continuam pendentes. F-BH2-1, F-BH2-5 e os bloqueios RUN-01 não são fechados
por estas correções. A correção F-VL2-2 já estava presente e não foi repetida
nem contada entre as quatro; falta rever a sua disposição global.

## 3. P1 — Integração e restantes correções por concluir

### INT-01 — Rever e concluir o trabalho já existente

- [ ] Atualizar o inventário de PRs abertos e ramos pendentes a partir do
  levantamento de 31/10 (62 PRs e 90 ramos nessa data): identificar alterações
  já integradas, commits únicos, dependências entre PRs, conflitos e gates.
  Incluir o suplemento da cadeia solo, sem o tratar como oito patches isolados.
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
- [ ] Tratar `F-BH2-3` juntamente com o achado canónico `A-BOOT-1-3`, pois o
  ledger o identifica como duplicado; manter uma única responsabilidade.

**Implementação da ordem BSP/LAPIC em 02/11/2026:** o arranque do diagnóstico
F-IRQ-11 reproduziu #PF em `0xffff8000fee00020`, antes de chegar às asserções.
Na configuração raw-APIC, o registo BSP na TLB lia o ID da LAPIC antes de
existir o seu mapeamento. O commit `29687e034ca3b8f630be9f732119004ee36ad935`
move os registos raw e lógico para depois do direct map e das folhas LAPIC e
IOAPIC, antes da propagação do kernel-half e dos utilizadores de shootdown.
As identidades BSP e os contratos de BootInfo/PMM são preservados.

A regressão da ordem falhou antes da alteração e passou depois. Compilaram
os três perfis de kernel e o UEFI; os três ciclos TCG acima passaram pela
inicialização de memória e chegaram à leitura real da IOAPIC, sem deslocar
o diagnóstico para antes de `mm::init`. O primeiro arranque falhado permanece
no arquivo da entrega cumulativa `fix/boot02-lapic-registration-order` em
`3fbbfe4d3348b01b87402e298b22f7a97f9bb776`, ligado no progresso F-IRQ-11.

**Estado: por integrar em Wave 1.** Esta correção resolve o fault concreto de
ordem de mapeamento; não identifica nem fecha o achado intermitente
F-E2E-SOAK-2, os itens de handoff abaixo ou a validação de boot completo/SMP.

**Progresso F-BH2-6 em 01/11/2026:** a frente
`fix/boot02-bounded-file-loading`, baseada em `21ea0e44b`, implementou limites
antes da alocação, conversão verificada, alocação falível e leitura até completar
os bytes anunciados pelo firmware. Limites do perfil atual: kernel/initrd
32 MiB cada e initramfs 64 MiB; não são um orçamento agregado de memória.
Só NOT_FOUND permite omitir imagens opcionais; ficheiros presentes inválidos
ou incompletos recusam o arranque. O formato dos seus conteúdos não é validado
por este recorte. A reserva física de F-BH2-1 é tratada na frente SEC-01 acima.

A fonte de produção e os gates foram validados em `5a7ceafb4`: dez testes novos,
960 testes host, 19 de documentação, 271/453 de componentes, seis builds de
kernel, bootloader/init e três arranques TCG smp1 A3. Duas cópias da imagem com
kernel/initramfs excessivos foram recusadas por OVMF/bootloader com TooLarge,
antes da entrada do kernel. Os 19 testes unitários ignorados anteriores mantêm
os mesmos nomes; não foram convertidos em sucessos.

**Estado: por integrar.** Os comandos, recusas reais, regressão anterior e
limitações estão em [BOOT-02 Files](docs/baselines/BOOT-02-FILES.md) e no
[manifesto](kernel/logs/solo-integration/boot02-files/manifest.json). Não se fecha
a integração nas outras linhas, F-BH2-1 nem os bloqueios RUN-01/SEC-01 restantes.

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

**Tooling observado em 01/11/2026:** na frente local F-GC-2, o Cargo reutilizou
o ELF de um worktree instrumentado quando dois checkouts partilharam
`CARGO_TARGET_DIR`; os hashes da imagem e do witness eram idênticos. A campanha
falhada foi conservada e a campanha completa passou num target exclusivo.
Este bloqueio é tratado na frente abaixo; a campanha anterior e o seu estado
continuam preservados no respetivo commit.

**Progresso VAL-01 em 01/11/2026:** a frente
`fix/val01-build-provenance`, baseada em `9b796a25d`, corrigiu o runner genérico
e passou a campanha em `308d11735`. Cada execução cria um target vazio e
exclusivo dentro do pai indicado por `--target-dir`. O recibo fixa checkout,
toolchain, digest dos inputs declarados e identidade desse target. Os ficheiros
que já existam no pai são preservados.

Os oito binários primários exigem eventos JSON do Cargo com `fresh=false`,
manifesto e fonte no checkout esperado e output no target privado. Cada output
é copiado imediatamente para um snapshot com SHA; o staging usa esses snapshots
e verifica as ligações entre builds e imagem. A validação volta a correr antes
e depois dos arranques. Recibos sem esta proveniência são recusados por
`--image-from`; mantém-se a recusa de reutilizar uma campanha que já executou
um guest.

Passaram 27 testes do runner, incluindo 19 novos; a prova com dois worktrees
Git reais reproduziu B a executar o binário A no cache partilhado e confirmou
os outputs A/B corretos nos targets privados. O replay de um primário cached
e o artefacto de outro checkout foram recusados. Passaram também 981 testes
host, 19 de documentação, 271/453 de componentes, seis perfis de kernel,
bootloader/init e três arranques TCG smp1 A3. Os seis ELFs de kernel coincidem
com os da entrega anterior; o código de produção do OS não mudou. As exclusões
anteriores mantêm-se.

**Estado: por integrar.** A proveniência cobre os inputs declarados e o percurso
do runner, com Cargo e compilador confiados; não constitui build hermético nem
atestado criptográfico. Os resultados, custos e compatibilidade do argumento
de cache estão em [VAL-01 Build Provenance](docs/baselines/VAL-01-BUILD-PROVENANCE.md)
e no [manifesto](kernel/logs/solo-integration/val01-build-provenance/manifest.json).
Os restantes gates VAL-01, RUN-01/SEC-01 e a integração continuam pendentes.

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
