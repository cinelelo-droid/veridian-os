# SEC-01 / F-IRQ-11 — retoma da validação interrompida

Data: 18/11/2026. Ramo: `fix/sec01-irq11-mask-serialization`, head
`ae99cfb072e0262947b9cb9edd9bcf3b1a45c6e1` (aditivo: este commit).
Linha: Wave 1 (`c1c46da607a1bdfb5a3d015860be15412c201089`) — a única que
contém o reaper/drain de bindings INTx onde o achado existe.

## Bloqueio original identificado com precisão

A campanha de 02/11 registou "falta de espaço durante a compilação" antes
de qualquer teste do harness histórico r01a. A retoma confirmou **dois**
bloqueios independentes, ambos preexistentes na base Wave 1:

1. **Erro de compilação (E0599)**: o espelho host de
   `create_kernel_thread` (`kernel/tests/r01a-host/src/lib.rs`) devolvia
   `usize`, mas a produção passou a devolver `Option<usize>` no
   w1-reclaim-thread; `kernel/src/cap/space.rs` (montado no harness via
   `#[path]`) chama `.expect(...)` no resultado. Corrigido neste commit:
   o espelho passa a devolver `Option<usize>` (devolve `None` quando não
   há slots livres, sem panic interno) e o único chamador do espelho
   (`r_w16_harness_m2::shadow_scheduler_mirror_behaviour`) foi atualizado.
   Os pins de forma/posicionamento dos outros testes não foram alterados.

2. **OOM do memcg na compilação da lib-test**: mesmo após (1), o `rustc`
   do alvo `r01a-host-invariants (lib test)` é morto por SIGKILL com
   `CONSTRAINT_MEMCG`. O cgroup do ambiente limita a
   aprox. 4,0 GiB (`memory.max` 4236247040); `memory.swap.max` é 0 e `swapon`
   é recusado (`Operation not permitted`), pelo que não é possível aliviar
   com swap. O pico observado do `rustc` foi aprox. **4,1 GiB RSS**.
   Tentativas: `--no-fail-fast --test-threads=1` com `RUST_MIN_STACK`
   pinado; `RUSTFLAGS=-Cdebuginfo=0` + `CARGO_INCREMENTAL=0` +
   `CARGO_BUILD_JOBS=1`; nightly pinnado `nightly-2026-09-02` com
   `-Zthreads=1`. Todas terminaram em SIGKILL de OOM na mesma fase. A
   suite r01a completa desta base, portanto, **nunca chegou a executar**:
   o "gates still required" original permanece.

## Gates executados nesta retoma

- Harness focado `irq11-host` (compila a função de produção
  `irq_atomic_commit` via `#[path]`): **7/7 passed**, incl.
  `all_five_sites_use_the_irq_atomic_commit`,
  `rebind_and_ack_cannot_overtake_the_old_mask` e
  `surviving_shared_binding_keeps_the_line_armed`.
- `cargo check --lib` do harness r01a com
  `R01A_HOST_REPO_ROOT` definido e `RUSTFLAGS=-Cdebuginfo=0`:
  **Finished**, sem erros (apenas warnings preexistentes). Este check
  agora inclui a correção do espelho (1) e valida tipos da lib
  montada, mas **não é execução de testes**.
- Sem QEMU/KVM no ambiente: os gates de arranque (incl. o diagnóstico do
  #PF em `mm::init` registado em 02/11) não foram tentados.

## Classificação

- O achado `F-IRQ-11` mantém-se **aberto na linha Wave 1**: a correção de
  produção (commit `054b9efb1` deste ramo) e o harness focado passam, mas
  a suite r01a completa e a validação nativa (TCG/SMP) permanecem por
  executar num ambiente sem limites de memcg e com QEMU.
- A correção do espelho é uma correção de infraestrutura do harness, não
  uma alteração de kernel; não altera código de produção nem a ABI.
- O defeito de assinatura existia já na base `c1c46da607`; a frente
  IRQ-11 não o introduziu.
