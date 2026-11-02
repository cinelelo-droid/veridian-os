# Handoff da cadeia cumulativa de solo

Atualizado em **02/11/2026**, após `git fetch --all --prune`.
Âmbito: oito entregas publicadas desde a baseline
`cb528d97a1648ce30521f2f763d418d82de4fc8b`, até
`daa0382653c7e6f6d7e7f49672dcd4049051232b`. Esta revisão acrescenta
documentação ao conjunto na frente `docs/base01-integration-handoff`.
**Estado do conjunto: por integrar.**

O [recibo](evidence/solo-handoff/handoff.json) fixa as 12 referências remotas
consultadas, os commits, os ficheiros de cada incremento, as ligações aos
recibos originais e as oito reverificações de arquivos. Não é uma recontagem
global dos PRs ou dos ramos do catálogo de 31/10.

## Qual ponta contém o conjunto

`origin/solo-integration` permanece em `cb528d97a1`. Cada entrega abaixo
descende da anterior; a última contém as sete primeiras. Existem **29 commits
no conjunto, zero exclusivos do destino e zero merge commits nesse intervalo**.
São oito marcos cumulativos de revisão, não oito patches independentes a
aplicar novamente. Não se devem duplicar alterações através de cherry-picks
das várias pontas.

| Ordem | Entrega publicada | SHA de entrega | Commits novos desde a linha anterior | Fonte dos gates dessa fase |
|---:|---|---|---:|---|
| 1 | `feat/base-01-verified-baseline` | `6e4619a86df030f595506ae7a240e898e5806dd9` | 6 | `f22b04ee57` para os arranques; host/build em `32b10a08c3` |
| 2 | `fix/sec01-bootinfo-initialization` | `21ea0e44b6306085831bc21d340013d0a05ef902` | 3 | `ec7b858d8c` |
| 3 | `fix/boot02-bounded-file-loading` | `99f2ad5e00619c54ecad93eb378043c809483c72` | 3 | `5a7ceafb42` |
| 4 | `fix/sec01-kernel-memory-ownership` | `a88f6200cb8706f51e341ceac18011fd5c1ce463` | 4 | `a7e16af587` |
| 5 | `fix/sec01-local-ioport-revocation` | `9b796a25d43b0c065a85bf4a9817cf1dbc65ffe0` | 7 | `0a45a90a35` |
| 6 | `fix/val01-build-provenance` | `3ef376e4e010969a73e076f1b4ed5325d80b204f` | 2 | `308d11735d` |
| 7 | `test/sec01-ring3-ioport-revocation` | `2a974c4c30c524f1dbc5ecf680e3e345892cf0ce` | 3 | `df5b86e5ce` |
| 8 | `docs/sec01-irq11-applicability` | `daa0382653c7e6f6d7e7f49672dcd4049051232b` | 1 | Revisão documental/modelos; sem novos gates do OS |

A ancestralidade permite um avanço fast-forward do destino nesse snapshot.
Isso é uma propriedade Git, não aceitação funcional ou revisão concluída.
Se o destino ou uma ponta avançar, calcular novamente a relação e rever o
delta antes de decidir a integração. O recibo é datado; a verificação offline
valida esse snapshot sem presumir que os nomes remotos ainda apontam para ele.

Native Alpha mantém `be9d07cb693ccc5a4baa11d00f6313b115d3d305`; os dois nomes
Wave 1 mantêm `c1c46da607a1bdfb5a3d015860be15412c201089`. Este handoff não
concilia essas histórias. O candidato de solo não entrega os percursos shell,
spawn, VFS e IA dessas linhas. Os oito conflitos numéricos de ABI 70–77 de
[BASE-01](../baselines/BASE-01.md) continuam a bloquear o transporte direto de
consumidores e dispatchers entre Native Alpha e Wave 1.

## O que rever como um conjunto

- O produtor tipado de BootInfo, os limites de leitura UEFI, a alocação da
  janela física de 64 MiB, o linker e a reserva no PMM. Kernel, bootloader e
  os contratos shared correspondentes devem ser avaliados e entregues juntos.
- A reconstrução local da IOPB, a exclusão do agendamento local durante o
  commit e os testes que observam a TSS ativa e IN em Ring 3. O perfil de init
  é opt-in; o caminho normal e o fixture selado A3 conservam a sua função.
- O runner com targets privados, eventos Cargo dos binários primários,
  snapshots e ligações da imagem. A correção de proveniência não certifica
  retroativamente as campanhas anteriores; estas conservam os seus contratos,
  falhas e limites originais.
- As disposições documentais: F-GC-2 continua aberto para SMP; F-IRQ-11 deve
  ser corrigido na implementação Wave 1 que contém o reaper. Os bloqueios
  RUN-01 e a integração das outras linhas permanecem abertos.

O recibo lista os ficheiros de cada incremento para orientar a revisão.
Os próprios [relatórios de baseline](../baselines/BASE-01.md) e os progressos
no [AGENTS.md](../../AGENTS.md) conservam as regressões, recusas e limitações.

## Que evidência foi reverificada agora

Os oito verificadores foram executados com sucesso, cada um no SHA de entrega
da sua linha na tabela, através de um worktree detached temporário. Os logs
[1](evidence/solo-handoff/1.log), [2](evidence/solo-handoff/2.log),
[3](evidence/solo-handoff/3.log), [4](evidence/solo-handoff/4.log),
[5](evidence/solo-handoff/5.log), [6](evidence/solo-handoff/6.log),
[7](evidence/solo-handoff/7.log) e [8](evidence/solo-handoff/8.log) e os seus
hashes ficam conservados. O worktree foi removido depois das verificações.

Os verificadores históricos comparam fontes com o recibo da respetiva fase.
Executá-los indiscriminadamente na ponta atual pode recusar a comparação
porque as fontes e o inventário evoluíram. Usar o SHA de entrega correspondente,
que já contém os artefactos e o verificador; o SHA dos gates pode anteceder
esse arquivo. Não remover a comparação de fontes para obter aprovação.

Estas execuções leram e validaram artefactos existentes. **Não recompilaram,
não repetiram testes host e não iniciaram guests.** As passagens 944, 950,
960, 972, 981 e 990 pertencem a baselines sucessivas e não se somam como
cobertura independente. Os modelos documentais IRQ-11 também não entram
nessas contagens.

A campanha normal mais recente, em `df5b86e5ce`, regista 990 testes host,
19 de documentação, 271/453 de componentes, seis perfis de kernel,
bootloader/init e três arranques TCG A3. A campanha dedicada da mesma fonte
regista três ciclos Ring 3 e um controlo histórico. Os 19 testes unitários e
o exemplo de documentação ignorados permanecem excluídos. Os resultados e
os respetivos limites estão em [SEC-01 Ring 3](../baselines/SEC-01-RING3-IOPB.md).

## Próxima execução de integração

1. Atualizar as referências e fixar os SHAs de destino e candidato. Se forem
   os deste recibo, rever os 29 commits cumulativos; se houver alterações,
   rever também o novo delta e resolver os conflitos na baseline escolhida.
2. Validar o conjunto no SHA final de integração. A matriz abaixo identifica
   o que repetir e o que continua a precisar de ambiente específico. A
   reverificação dos arquivos acima não substitui essa campanha.
3. Registar revisão de autoridade, compatibilidade e concorrência, os inputs,
   comandos, recusas, falhas/timeouts e limitações. Só então atualizar os
   estados globais correspondentes à integração efetivamente aceite.

| Recorte | Gate para a integração |
|---|---|
| Kernel/componentes, UEFI e init | Campanha normal com `tools/check-integration-baseline.py`, seis perfis e três arranques A3; output novo e target privado |
| Revogação local observada em Ring 3 | `tools/run-ioport-ring3.py`, com a campanha normal como pré-requisito, três ciclos e `--with-before` |
| Recusas UEFI de ficheiros e memória | Repetir as recusas aplicáveis com os inputs finais; receitas em [BOOT-02 Files](../baselines/BOOT-02-FILES.md) e [SEC-01 Kernel Memory](../baselines/SEC-01-KERNEL-MEMORY.md) |
| IRQ-11 Wave 1 | Execução na linha que contém o reap/drain; critérios em [IRQ-11 Scope](../baselines/SEC-01-IRQ11-SCOPE.md) |
| RUN-01, shell/spawn/IPC/VFS | Campanhas E2E na linha que fornece esses serviços, após conciliar os contratos; a campanha A3 não as cobre |
| SMP, KVM, IRQ/DMA e hardware | Campanhas no ambiente correspondente; não promover os resultados TCG smp1 a essa cobertura |

O runner atual exige campanhas e builds com proveniência. `--target-dir`
designa o pai de um target novo por campanha. `--image-from` é limitado a
falhas anteriores à execução do guest; não serve para reutilizar os arranques
aprovados deste arquivo como uma nova campanha de integração.

## Reverificar e atualizar este mapa

Num checkout com os objetos Git inventariados:

```bash
python3 -B docs/branches/evidence/solo-handoff/verify.py
```

Para reconstruir o recibo e repetir apenas as verificações de arquivos:

```bash
git fetch --all --prune
python3 -B docs/branches/evidence/solo-handoff/verify.py --record --archives
```

O segundo comando escreve os logs e o recibo desta documentação e cria/remove
um worktree temporário. Não move branches de integração. Recusa pontas remotas
locais diferentes das fixadas no mapa; nesse caso, reavaliar e atualizar o mapa
antes de regenerar o recibo. PRs, CI, billing e a contagem global de branches
não foram consultados nesta revisão.

O modo de recolha requer espaço para um checkout temporário e acesso de escrita
a `/workspace/scratch`, também usado pelos relatórios dos verificadores
históricos. A verificação normal do mapa não cria esse checkout.
