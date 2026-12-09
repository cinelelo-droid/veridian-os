# PR #906 — resolução de conflitos com Solo

Data: 09/12/2026. Head anterior: `2edd373a7`. Base incorporada:
`solo-integration` em `2b097304f`. O merge preserva ambos os históricos;
não há rebase, force-push ou alteração da base do PR.

O único conflito textual era no fim do harness
`kernel/tests/r01a-host/src/lib.rs`: a base acrescentou novos módulos de
teste no mesmo local onde o PR monta o helper de recuperação do registry.
A resolução conserva todos os módulos de ambos os lados e os imports das
constantes IPC shared. Retirando apenas as sete linhas próprias do PR,
o harness resultante é byte a byte o da base atual.

O merge automático de `registry/src/main.rs` também foi revisto: conserva
a tabela restart-safe da base (`ServiceTable`, com substituição do endpoint
ao re-registar um nome) e o tratamento de erros/rearm único do PR. O helper
de recuperação é idêntico ao head anterior e a tabela é idêntica à base.
Não foram alterados protocolos, constantes, gates ou timeouts para resolver
o conflito. Whitespace preexistente nos commits da base não foi reformulado;
o diff próprio do PR contra a nova base passa `git diff --check`.

Verificação local na árvore resolvida, toolchain `nightly-2026-09-02`:

```sh
CARGO_TARGET_DIR=/tmp/pr906-dec09-host \
  bash tools/run-r01a-host.sh --locked -- --test-threads=1
```

Resultado: 1 682 testes e 19 doctests passaram; 19 testes e um doctest
ignorados preexistentes. Inclui os cinco testes do helper de recuperação e
os testes da tabela restart-safe. O build Release do registry para
`x86_64-unknown-none`, com `agent.ld`, entry `_start`, max-page-size 4096 e
modelo static/small, também passou. Não restam entradas unmerged no index.

Não foi repetida a campanha QEMU: esta resolução não altera o comportamento
do helper, e os resultados históricos não são apresentados como evidência
nova de runtime. A disponibilidade prolongada continua aberta conforme a
[revalidação anterior](2026-12-05-registry-review.md). O PR permanece aberto
e draft, sem merge, enqueue ou alteração das definições de auto-merge.
