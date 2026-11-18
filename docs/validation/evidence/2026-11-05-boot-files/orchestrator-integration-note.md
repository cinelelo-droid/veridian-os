# Nota de integração do orquestrador — 18/11/2026

Estado da integração da stack de boot em solo-integration:

- PR #901 (F-BH2-7, BootInfo) integrado por rebase: commits 70363cf/8590459.
- PR #902 (F-BH2-1/2/4, janela do kernel) integrado por rebase: commits 27e522a/d5e60fe.
- PR #903 (F-BH2-6, limites de ficheiros de firmware): reencaminhado para
  solo-integration após revisão do orquestrador sem defeitos. A comparação
  byte a byte confirmou que os 17 ficheiros fora do delta deste PR são
  idênticos entre solo-integration (d5e60fe) e a head 9d5f56b; o estado de
  mergeabilidade do GitHub permaneceu bloqueado (dirty) após o reencaminho
  da base. Este commit existe para forçar o recálculo da mergeabilidade.

Nenhuma alteração de código foi feita neste commit. Os gates deste PR
correm à responsabilidade do autor no head validado 9d5f56b (correção
5c940a1e); ver docs/validation/2026-11-05-boot-files.md.
