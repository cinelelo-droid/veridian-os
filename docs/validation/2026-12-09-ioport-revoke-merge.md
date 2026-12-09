# PR #904 — conciliação da revogação IOPB com Solo

Data: 09/12/2026. O merge `0bc7429d9` incorpora `solo-integration` em
`2b097304f` sobre o head publicado `bb59a2d50`. Ambos os históricos são
preservados; não houve rebase, force-push nem alteração da base do PR.

## Resolução dos conflitos

- **TSS:** preservados o renderer canónico `io_bitmap::replace`, o reset do
  sentinel `0xff`, a exclusão de IRQs durante a substituição local e a prova
  de identidade do descritor TSS ativo. Os nomes usados pelo PR delegam nos
  helpers canónicos, evitando dois algoritmos de bitmap divergentes.
- **Scheduler:** o dispatch usa o mesmo renderer da atualização local. Foram
  conservados o refresh local da base, o contador usado pelo self-test e o
  percurso remoto do PR: pedido servido no IPI de preempção, ACK só depois
  do refresh e esperas limitadas. O modelo puro `remote_disarm` da base é
  preservado; os seus testes não certificam o driver IPI do PR.
- **Syscalls:** preservadas as fases separadas THREADS / CAP_SPACE / THREADS,
  as guardas de geração/CSpace/CDT e o `try_lock` que serializa enable/revoke.
  A varredura faz sempre commit local, mesmo sem TCBs, antes de devolver a
  máscara dos CPUs que precisam de sincronização. A espera por ACK não
  retém CAP_SPACE. Falha de envio/ACK continua sem devolver sucesso.
- **Harness:** conservados todos os módulos da base e os testes TSS do PR.
  O pin do commit local acompanha a escrita condicional generation-safe e
  também exige identidade CDT, owner ativo e commit local antes do ACK remoto.
  Os testes TSS verificam agora explicitamente a reposição do sentinel.

Os dois self-tests nativos são executados: a prova da base que concede e
nega o bitmap inteiro e a prova do PR que revoga um port preservando dois
grants e o contador de context switches. Nenhuma destas provas executa
IN/OUT em Ring 3 ou substitui a prova de titular remoto.

## Verificação da árvore integrada

Toolchain `nightly-2026-09-02`. Comandos e resultados completos resumidos em
[evidência do merge](evidence/2026-12-09-ioport-merge/).

```sh
CARGO_TARGET_DIR=/tmp/pr904-dec09-host \
  bash tools/run-r01a-host.sh --locked -- --test-threads=1
cargo build --locked -p veridian-kernel --target x86_64-unknown-none \
  --features bringup-self-tests
cargo build --locked -p veridian-kernel --target x86_64-unknown-none \
  --features bringup-self-tests,r02b-i3ar2-linearizable
cargo build --locked --release -p veridian-kernel \
  --target x86_64-unknown-none --features bringup-self-tests
```

Passaram 1 679 testes host e 19 doctests; permanecem os 19 testes e um
doctest ignorados da base. Inclui os dois testes TSS do PR e os 34 testes
locais/modelo remoto de IoPort. Os dois builds bringup, o build Release,
o check kernel default e o bootloader Release passaram.

O kernel Release foi executado a partir do checkpoint limpo `0bc7429d9`
em QEMU/TCG q35, CPU max, 512 MiB, um vCPU e sem initrd. Passaram os
marcadores de bitmap inteiro, revogação local com zero context switches,
T8b e live self-revoke; o kernel chegou ao scheduler. O timeout de 25 s
devolveu 124 depois das provas e do idle esperado sem initrd. O serial
integral está comprimido, com hash dos bytes originais; não é smoke de shell.

O diff próprio contra a base atual passa `git diff --check`. Whitespace
preexistente nos commits da base foi mantido sem limpeza alheia ao merge.
Não restam entradas unmerged no index e o head publicado inclui a base.

## Limites mantidos

F-GC-2 continua condicionado à campanha de titular remoto ativo, migração,
reutilização do TCB, concorrência e falhas de ICR/ACK com SMP admitido. Não
se executaram KVM/hardware e o pass local não demonstra fail-stop global.
As observações e limitações anteriores continuam no
[registo de IOPB](2026-11-05-ioport-revoke.md). O PR permanece aberto e draft,
sem merge, enqueue ou alteração das definições de auto-merge.
