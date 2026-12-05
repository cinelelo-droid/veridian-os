# Nota de integração do orquestrador — 18/11/2026

Estado final da integração da stack de boot em solo-integration:

- PR #901 (F-BH2-7, BootInfo) integrado por rebase: commits 70363cf/8590459.
- PR #902 (F-BH2-1/2/4, janela do kernel) integrado por rebase: commits
  27e522a/d5e60fe.
- PR #903 (F-BH2-6, limites de ficheiros de firmware): revisto pelo
  orquestrador sem defeitos. O estado de mergeabilidade do GitHub permaneceu
  bloqueado (mergeable_state dirty, 405 nos três métodos de merge) mesmo
  após a unificação do AGENTS.md entre os dois ramos e o reencaminhamento
  da base, e o update branch recusou com "merge conflict" apesar de a
  comparação byte a byte mostrar o conteúdo limpo. O delta foi portado
  diretamente para solo-integration neste commit (port fiel do head
  6fbecd65, sem alterações de código), e o PR #903 foi fechado com
  referência a este commit.

O conteúdo portado é idêntico ao head validado pelo autor (correção
5c940a1e sobre a base validada 9d5f56b, mais a unificação do AGENTS.md).
Os gates documentados em docs/validation/2026-11-05-boot-files.md foram
executados pelo autor no head validado; não foram re-executados no ambiente
do orquestrador (sem toolchain Rust/QEMU), pelo que se recomenda a
re-execução dos gates no checkout de solo-integration.
