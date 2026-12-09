# BASE-01 — disposição dos achados por linha em 05/11/2026

Este registo evita transportar correções duplicadas ou confundir ausência de
um mecanismo com o fecho do defeito de outra linha. A baseline Solo usada é
`cb528d97a1648ce30521f2f763d418d82de4fc8b`, com a stack desta tarefa; Wave 1
foi inspecionada no SHA `c1c46da607a1bdfb5a3d015860be15412c201089` e Native
Alpha em `be9d07cb693ccc5a4baa11d00f6313b115d3d305`.

## F-VL2-2 — correção já integrada na Wave 1

O commit `9c2c9f327e115ad4d35f3c700481dc27811e4d75`
(`vm: gate inject_dest consume on deliverable-class commits`) já é ancestral
da referência Wave 1 consultada. `kernel/src/vm.rs` só consome
`take_inject_dest()` para `vector >= 32`; commits de exceção preservam a
designação. O `OPEN` do ledger nessa referência não corresponde à presença
da correção. Não existem `kernel/src/vm.rs` nem esse percurso de injeção na
baseline Solo atual, pelo que não foi criada uma segunda implementação.

Foi criado um worktree detached, limpo, no SHA Wave 1, e executado:

```sh
cd /tmp
R01A_HOST_REPO_ROOT=/tmp/veridian-wave-check \
RUST_MIN_STACK=16777216 CARGO_BUILD_JOBS=2 \
cargo test --manifest-path /tmp/veridian-wave-check/kernel/tests/r01a-host/Cargo.toml \
  r_f_vl2_2_inject_dest_gate -- --test-threads=1
```

Resultado: **7 passaram, 0 falharam, 16 052 filtrados**. Cobertura: exceção
preserva designação, commit dirigido consome, broadcast sem designação,
recusa por latch ocupado, fronteira 31/32, exceção demotável e guarda da
classe de consumo. O fixture executa os corpos reais das portas de
capacidades com backend ModelOnly; o consumo entre commits é modelado pelo
teste existente. Não demonstra syscall completo, VMX/SVM, SMP ou hardware.

A primeira invocação sem `R01A_HOST_REPO_ROOT` falhou em macros `env!` de
outros módulos do harness; foi interrompida após diagnosticar o erro de
invocação. A repetição acima satisfez o contrato de raiz do harness sem
alterar testes ou o código Wave 1. Logs locais: `/tmp/veridian-wave-vcpu.log`
e `/tmp/veridian-wave-vcpu-rooted.log`.

## F-GC-1 — duplicação de trace continua apenas na Wave 1 consultada

`PENDING_AFTER_SET` aparece uma vez em
`solo-integration:kernel/src/syscall/mod.rs` e duas vezes consecutivas no
percurso `SYS_SEND` da Wave 1. A stack Solo mantém uma emissão. A ausência
de duplicação nesta linha não corrige a outra, e não foi alterado o ledger
nem publicada uma correção Wave sem a respetiva regressão.

## F-IRQ-11 — não confundir ausência de reap com correção

A baseline Solo não tem a recuperação/reutilização de bindings IRQ que
origina a máscara tardia descrita. Não equivale a um mecanismo de isolamento
validado. Na Wave 1, o reap retira bindings sob `BOUND_INTERRUPTS`, mas
devolve linhas para máscara posterior; `irq_line_still_bound` também solta
o lock antes do MMIO. Um rebind/ACK pode intercalar-se antes dessa máscara.
O achado continua aberto nessa linha.

Native Alpha mascara enquanto mantém o lock de bindings, mas usa uma
disciplina de locks distinta; não foi transplantada sem conciliar CAP/BOUND
e contexto IRQ. A futura integração deve serializar a confirmação de linha
livre e a máscara com bind/ACK, mantendo o caminho MSI separado. Não foi
executado um teste IRQ/SMP nesta frente.

## RUN-01 — baseline de userland continua necessária

Os serviços Wave 1 de spawn/PM e VFS não existem nesta linha Solo. O smoke
TCG atual dá evidência do boot/init e expôs limites/diagnósticos do loader,
mas não reproduz os protocolos `SPAWN_OP_ARG` nem os achados de capabilities
de serviços Wave. Os três achados RUN-01 continuam por validar na integração
correta. Não se usa uma redução de perfil como substituto do gate completo.
