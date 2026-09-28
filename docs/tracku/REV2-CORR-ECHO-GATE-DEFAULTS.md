# REV2-CORR-ECHO-GATE-DEFAULTS

**Alvo:** lane corretiva `corr/echo-gate-defaults` @`6376c221` (PR #12,
stacked sobre `rev/echo-gate-chain` `f3b3d88d` — cadeia impl
`devin/1790601984-echo-verifier` `78f96618` → `feat/echo-envp-argc0`
`7abc68ea` → `feat/echo-bounds` `be80d74e` → `rev/echo-gate-chain` →
`corr/echo-gate-defaults`). Ela alega fechar m-EGC-1 (3 chamadas do
runner vinculando o default mutável de `--stage`), n-EGC-2 (offset
opt-in nas duas superfícies) e n-EGC-3 (callers offsetless
eliminados), e declara m-EGC-2 **deferido** ao crossing. Review hostil
de segunda passagem em `rev2/corr-echo-gate-defaults`; produção,
ferramentas e pins do sujeito intactos — esta review só adiciona pins,
doc, ledger e sidecar (mais os re-aims de census sancionados pela
convenção `Re-aim`).

**VERDICT: SOUND — 0c/0M/0m/1n.** As três closures alegadas foram
re-derivadas em nível de mecanismo e evidência, e o deferral de
m-EGC-2 é honesto: nenhum lado foi escolhido, a forma de união que o
crossing deve preservar está íntegra nesta cabeça, e a topologia não
foi falsificada. O único residual é um nit na superfície de pins — a
mesma classe de perigo de m-EGC-1, rebaixada porque o default de hoje
(`envp-recover`) coincide com o estágio que os calls pretendem
verificar.

## Re-derivação em nível de mecanismo

### 1. Topologia — VERIFICADO

`git merge-base --is-ancestor` confirma `be80d74e` ⊂ `f3b3d88d` ⊂
`6376c221` na linha impl e `f5d2af51` **não é ancestral** de HEAD — a
cabeça review-stack não foi mergeada nem cherry-picked (probe de pin
`crossing_deferral_honest_no_side_picked`). O deferral é estado real,
não prosa.

### 2. m-EGC-1 (runner) — FECHADO, re-derivado

`tools/check-boot-smoke.sh`: as **12** invocações de
`python3 tools/verify-echo-readback.py` (:797–:944) carregam
`--from-offset "$echo_injection_offset" --stage X` explicitamente — 10
pernas da máquina + as 2 chamadas de veredito envp-recover — e a
checagem de presença :384 (`-f`) não é uma chamada. Os 10 estágios do
runner são exatamente os 10 `choices` do argparse — zero drift de nome
(pin `runner_verify_calls_explicit_stage_and_offset`). O offset único
`wc -c` continua amostrado antes da primeira injeção.

### 3. n-EGC-2 (superfície offset) — FECHADO, provado live

`verify(serial, stage, from_offset)` posicional-obrigatório;
`--from-offset required=True` no argparse; o binding straddle
(`from_offset` pode cair no meio da linha; `first_line` derivado da
contagem de bytes) está disclosado no corpo da função. Probes live na
cabeça: CLI sem `--from-offset` → exit≠0 no argparse; `verify(b'',
'export')` 2-arg → TypeError (pin
`mandatory_offset_surface_fails_closed`).

### 4. n-EGC-3 (callers) — FECHADO em todas as superfícies

Todo caller in-tree vincula offset: calls subprocess dos pins carregam
`--from-offset`, os harnesses runpy ganharam o terceiro posicional, e
os call sites do fixture-runner estão marcados como não-CLI. Serial
triádica re-verificada byte-exato nos offsets de sidecar
(34041/33543/33116) com sha256 `16897801…`, `0a7d20ee…`, `e868f74d…`
conferidos contra as sidecars das lanes; prefixos truncados
rejeitam fechado no estágio `export`; suite de fixtures verde com
todas as chamadas 3-arg (pin `committed_serials_reverified_at_recorded_offsets`,
`fixture_suite_green_and_fully_offset_bound`).

### 5. m-EGC-2 (crossing) — DEFERRAL HONESTO

- `pre-convergence` disclosado no docstring do pin do sujeito e na row
  do ledger; a row **não** lista m-EGC-2 entre as closures.
- A forma de união prescrita pela review está íntegra nesta cabeça:
  `required=True` + as 10 `choices` + `default="envp-recover"` — o
  merge futuro só precisa manter os três.
- A prosa impl-side da row `echo-readback-r1` ("anywhere in the
  capture") está intacta — um theirs-pick contrabandeado teria
  introduzido "anywhere after the bound echo"; ausente.
- Replay `git merge-tree` do crossing ainda conflita (~18 regiões) —
  o deferral é necessário, não preguiça.

### 6. Census e bookkeeping — CONSISTENTE

`| ` rows 439→440 com esta row; 17 literais re-apontadas em 16
arquivos sob a convenção `Re-aim (rev2-corr-echo-gate-defaults)`;
central-table users inalterado em 102; zero `||` disjuntos
adicionados; zero bytes de produção.

## Caça hostil (resultados)

- `tools/`, scripts, docs: nenhuma chamada de verificador residual sem
  `--stage`/`--from-offset` fora da superfície de pins — runner limpo
  12/12; wrapper `check-echo-readback.sh` é `exec` fino sem calls
  próprios.
- Stage-name drift: nenhum — conjuntos runner ≡ argparse choices.
- Serial byte-verification: triádica re-verificada nos offsets e
  digests registrados; truncamento rejeita.
- Sidecar do sujeito: alega `6854 passed; 0 failed; 19 ignored` —
  reproduzido verbatim nesta máquina (`cd /tmp && RUST_MIN_STACK=…
  cargo test … --lib`), count confere.

## Findings

| ID | sev | site | evidência | disposição |
|---|---|---|---|---|
| n-CEGD-1 | n | `kernel/tests/r01a-host/src/r_echo_bounds.rs` :90, :107 | as duas chamadas success-asserting do verificador (`--from-offset` apenas) ainda vinculam o default mutável `envp-recover` — a auditoria do sujeito varreu a superfície de pins por `--from-offset` e não por `--stage`, então o residual da classe m-EGC-1 sobreviveu ali. Hoje verifica o estágio certo por convenção de nome; um drift futuro do default enfraquece o assert em silêncio com exit 0 | pin `defect_n_cegd1_impl_pins_bind_mutable_stage_default` fica vermelho nesta cabeça e verde quando `--stage envp-recover` (ou equivalente) aterrissar nas duas chamadas |

## Disposição

SOUND. As closures alegadas são reais e auditáveis; o deferral de
m-EGC-2 é disclosado e verificavelmente não-resolvido (nenhum lado
escolhido, união preservada). n-CEGD-1 é nit: corrige-se nomeando
`--stage` nas duas chamadas de `r_echo_bounds.rs` — sem urgência de
REVISE porque o comportamento atual é correto por construção do
default, e a row do ledger carrega o achado.

## Reprodução

```
cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> \
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib
# esperado: 6860 passed; 1 failed (defect_n_cegd1_*); 19 ignored
python3 tools/test-verify-echo-readback.py   # 7/7 OK
```
