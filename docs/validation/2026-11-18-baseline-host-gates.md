# BASE-01 — Gates host da baseline integrada (re-execução)

Data: 18/11/2026. Ramo: `solo-integration`, commit
`beada4ab9a42d40a21b501592aa04f3e9c82b89b` (pós merges #901/#902/#903/#905).
Executor: orquestrador (re-execução exigida pelo AGENTS.md BASE-01 antes de
declarar a baseline certificada; os gates dos PRs integrados tinham sido
documentados pelos autores e ainda não re-executados neste ambiente).

## Ambiente

- rustc `1.100.0-nightly (5db7f4be8 2026-09-01)` — pinnada em
  `rust-toolchain.toml` (`nightly-2026-09-02`).
- Sem QEMU/KVM disponível neste ambiente: os gates de execução (smoke TCG,
  arranques A3) não foram re-executados e permanecem cobertos apenas pela
  evidência de 05/11/2026 dos autores.

## Gates executados

Suite host r01a, executada fora da raiz do repo (o `.cargo/config.toml` da
raiz ativa `build-std` e duplica lang items no harness host — o harness
declara `[workspace]` próprio precisamente para não herdar essa configuração):

```sh
(cd / && RUST_MIN_STACK=16777216 cargo test \
  --manifest-path "$REPO/kernel/tests/r01a-host/Cargo.toml" \
  --no-fail-fast -- --test-threads=1)
```

Resultado: **948 passed; 0 failed; 19 ignored** (lib), 0 passed/1 ignored
(bin), **19 doctests passed**. Os nomes dos 19 ignorados são os preexistentes,
incluindo o doctest esperado e os unit deliberadamente `#[ignore]`.

Builds do kernel (na raiz do repo, com a configuração `build-std` aplicada):

```sh
cargo build -p veridian-kernel --target x86_64-unknown-none \
  --features bringup-self-tests
cargo build -p veridian-kernel --target x86_64-unknown-none \
  --features bringup-self-tests,r02b-i3ar2-linearizable
```

Ambos **Finished** sem erros (apenas warnings preexistentes, incluindo os
`unexpected_cfgs` conhecidos dos features do kernel para o harness host).

## Classificação e limites

- Falhas reais: nenhuma nos gates acima.
- Os 19 testes ignorados mantêm-se como exclusões deliberadas e
  preexistentes; nenhum ignorado foi reclassificado nesta re-execução.
- Esta re-execução cobre os gates **host e builds** da baseline integrada.
  Não certifica: arranque TCG/KVM, SMP/IA, percursos userland Wave 1 (não
  presentes nesta linha), nem a prova SMP em falta do F-GC-2 (PR #904).
- Delta vs. registo E1-R2 de 05/11: a baseline cresceu com os merges
  #901–#905; a suite passou de 947 para **948** testes (o teste T8b de
  integração do grant-scan somado no squash `73cbc1e1`).
