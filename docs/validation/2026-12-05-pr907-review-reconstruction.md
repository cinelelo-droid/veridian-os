# PR #907 — triagem sobre a baseline Solo

## Decisão de integração

O comentário de revisão de 18/11/2026 realinhou o PR para `solo-integration`
e identificou o ownership da janela como já entregue pelo PR #902. A base
consultada é `beada4ab9`; `AGENTS.md` continua byte a byte o da baseline.

O merge anterior tinha tornado a base ancestral, mas importava também toda
a árvore Wave, não apenas o delta original deste PR. A reconciliação agora
restaura a árvore canónica e reaplica apenas o CI que corresponde aos seus
produtores e contratos. É um novo commit no ramo publicado: não há rebase,
force-push, alteração da base nem perda dos commits/evidências anteriores.
O checkpoint anterior está preservado em `4cf805b9f`.

## Disposição do feedback

- **Ownership:** bootloader, paginação, PMM, linker e contrato BootInfo ficam
  exatamente como em `solo-integration`. O PR #902 mantém a responsabilidade
  por F-BH2-1/2/4; não se duplica a implementação nem a sua alegação de fecho.
- **Shell TCG Wave:** `shell`, `bootcheck`, `userland_rt`, manifestos e portas
  de spawn da Wave não existem nesta baseline. O seu restauro e as correções
  de scratch/exit-status não são um port isolado; ficam preservados no
  checkpoint anterior para uma integração própria, não importados em bloco.
- **Timer e wrapper CALL:** a baseline já escreve o count LAPIC depois de
  desmascarar o LVT e já declara RDI/RSI como `inout` no CALL. Não se transporta
  a correção de uma implementação diferente nem se altera a ABI Solo.
- **CI:** são portados o host-suite completo da baseline, os testes de
  componentes/crates e checks apenas dos packages/features existentes. O
  nome `tcg-boot-smoke` passa a executar o runner nativo Solo já existente,
  com o mesmo perfil Release/TCG/512 MiB/120 s documentado na campanha
  de grant-scan, sem desativar multiprocess nem alterar o seu predicado.
  Este gate verifica KV nativo, não uma shell Wave nem SMP/hardware.
  A instalação usa o snapshot oficial Ubuntu de 05/11/2026, que conserva
  exatamente os pins QEMU/OVMF do setup canónico, sem os atualizar para
  contornar a remoção das versões antigas dos mirrors correntes. Os checks
  de crates freestanding indicam explicitamente `x86_64-unknown-none`.
- **ABI freeze/replay Wave:** não existem nesta linha o manifesto congelado
  nem a sua superfície completa. Os scripts e respetivas emendas não são
  importados isoladamente. Os gates ABI/INV-POSIX próprios de Solo continuam
  no host-suite. `abi-freeze` e `freeze-guard` foram classificados como
  informativos pelo pedido atual; não são perseguidos nem usados como veto.
- **Re-aims host:** não se transplantam os testes Wave que dependem de
  contratos ausentes. A suite canónica de Solo é mantida inteira, incluindo
  lifecycle, ownership, capacidades, IRQ e recusas; nenhuma falha é marcada
  como ignorada ou convertida em expected-red para obter um PASS.

Os resultados anteriores de TCG e host correspondem à árvore Wave conciliada
e não certificam esta reconstrução. A verificação desta árvore é registada
separadamente; mantém-se a distinção entre build, host, TCG, SMP e hardware.
