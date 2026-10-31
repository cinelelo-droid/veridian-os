# REVIEW-ECHO-GATE-CHAIN-1

**Alvo:** a cadeia inteira do gate echo claimed-COM1 — cadeia de implementação PRs #2/#3/#5 (`devin/1790601984-echo-verifier` `78f96618` → `feat/echo-envp-argc0` `7abc68ea` → `feat/echo-bounds` `be80d74e`, base `hoplite/parion-f1e092d0` merge-base `4e64a47f`) e cadeia de revisão PRs #4/#6 (`rev/echo-readback-r1` `a8618c91` → `corr/echo-verifier-nits` `f5d2af51`, também sobre `78f96618`). Review hostil cross-lane isolada em `rev/echo-gate-chain` sobre o topo impl `be80d74e`; produção, ferramentas e branches intactas — esta review só adiciona pins, doc, ledger e sidecar.

**VERDICT: SOUND — 0c/0M/2m/3n.** Cada cabeça da cadeia é internamente coerente (máquina de estados, seriais committed, fixtures) e os fixes de n-ERR1-* compõem corretamente quando o crossing é resolvido semanticamente — mas o crossing **não é clerk-clean em nenhuma ordem** (simulado nas duas direções) e duas superfícies publicam invariantes que a outra não conhece. Toda evidência é QEMU TCG committed re-verificada offline; nada aqui é evidência de hardware; nenhum run QEMU novo nesta review (o gate TCG live pertence à sessão-mãe).

**Disclosure de atribuição:** o arquivo de assignment desta sessão (`/home/ubuntu/review-echo-gate-chain-prompt.txt`) não existia nesta máquina — o prompt foi escrito no home da sessão-mãe, que não compartilha filesystem com filhos. O escopo ("coerência da máquina de estados, compatibilidade serial, drift de stage default, consistência de census" sobre a cadeia de verificador+runner das PRs #2/#3/#5/#6) foi reconstruído dos registros de planejamento da sessão-mãe; esta review executa exatamente esse escopo.

## Re-derivação em nível de mecanismo

### 1. Topologia do stack — VERIFICADO

`git merge-base --is-ancestor` em todos os elos: `4e64a47f` ⊂ `78f96618` ⊂ `7abc68ea` ⊂ `be80d74e` (impl) e `78f96618` ⊂ `a8618c91` ⊂ `f5d2af51` (review). As duas cadeias divergem exatamente em `78f96618` — o ponto do crossing. Nenhum elo fora de ordem; todos os commits referenciados nas sidecars existem e são ancestrais como alegado.

### 2. Máquina de estados do runner — COERENTE no topo impl

`tools/check-boot-smoke.sh` (`be80d74e`, bloco :690–944): `echo_injection_offset="$(wc -c < "$log_path" | tr -d ' ')"` amostrado uma única vez imediatamente antes de `printf 'export ECHO_V=lit\n' >&8`; a máquina avança export→args→bare→envp-pos→envp-neg→bare0→argv-bound→envp-missing→envp-over→envp-recover, cada estágio **verify-gated** antes da injeção seguinte (`elif [[ "$echo_stage" == "X" ]] && python3 ... --stage X` precede o próximo `>&8`) — o runner não pode ultrapassar o verificador. As pernas envp-over/envp-recover carregam injeção dupla (flood `for` + `run echo`), compatível com os prefixos glue-tolerant `(?:veridian> )?` do verificador. Todas as chamadas carregam `--from-offset "$echo_injection_offset"`.

**Mas três chamadas omitiram `--stage`** (:837 perna envp-recover, :876 verdict no sidecar, :944 guarda final) e vinculam o default mutável do argparse — ver m-EGC-1.

### 3. Compatibilidade serial — VERIFICADO byte-for-byte

As três seriais committed re-verificam no verificador do topo impl e no verificador composto do crossing:

| serial | sha256 | offset sidecar | estágio | veredito |
|---|---|---|---|---|
| `echo-readback-r1.serial.log` | `16897801…c9fd4a` | 34041 (mid-prompt `veridian> `) | bare | `PASS: argument pid=9 code=3; bare pid=10 code=1` |
| `echo-envp-argc0.serial.log` | `0a7d20ee…ca63` | 33543 | bare0 | `PASS: … envp pid=11 code=30 pid=12 code=31; bare-RUN pid=13 code=9` |
| `echo-bounds.serial.log` | `e868f74d…3c8c` | 33116 | envp-recover | `PASS: argv bound refused; missing-arg pid=14 code=32; envp overflow refused; recovery pid=15 code=1` |

Prefixos truncados das mesmas seriais falham fechados no estágio `export` (probe de pin `committed_serial_triad_reverified`) — a cadeia não pode ser satisfeita por meia-captura.

### 4. O crossing não é clerk-clean — VERIFICADO por replay

Simulação das duas ordens num worktree descartável (`simA` = review stack primeiro; `simB` = impl primeiro):

- **simA**: merge de `7abc68ea` sobre `f5d2af51` → **18 arquivos em conflito** (verificador, fixtures, lib.rs, TRACK-U, 11 pins census); merge subsequente de `be80d74e` → mais 14. **simB**: merge de `a8618c91` sobre `be80d74e` → 14 conflitos; `f5d2af51` → 18. Simétrico: cruzar as cadeias nunca é merge de arquivo livre.
- A assinatura `def verify(serial, stage, from_offset: int)` (offset mandatório, n-ERR1-1) **auto-mergeia corretamente** nas duas ordens — só o lado review tocou a linha da assinatura; o comentário de disclosure straddle também sobrevive.
- O bloco argparse conflita no crossing com `7abc68ea` e auto-mergeia para a união correta (`default="envp-recover"` + `required=True`) no crossing com `be80d74e` — porque o merge-base do segundo cruzamento já incorpora a primeira resolução.
- **Resolução correta demonstrada no scratch tree**: união semântica do argparse + port dos call sites sem offset + fixtures 11× 2-arg → 3-arg. Resultado: 7/7 fixtures OK, as 3 seriais re-verificam, census recount 439 (`| ` rows, conferido), pins `defect_n_err1_*` de n-ERR1-1/2/3 **viram verdes** no composto (fix presente, expected-red satisfeito).

### 5. Census e ledger — CONSISTENTE por construção, divergente por mecânica

TRACK-U `| ` rows: 435 no merge-base impl → +envp-argc0 (436) → +bounds (437) no impl; +rev-echo-readback-r1 (436) → +corr-nits (437) no review. Composto = **439** (conferido por recount no scratch). As ~12 pins census afirmam o count **stack-local** de cada lado — qualquer resolução single-side deixa ≥1 assert vermelha até o recount corretivo; é clerk-level mas ubíquo (n-EGC-4). O texto da row `echo-readback-r1` reescrito por #6 ("anywhere after the bound echo") vence no composto — e o needle assert `!own_row.contains("anywhere in the capture")` (n-ERR1-3) fica verde somente com esse lado; um ours/theirs cego reintroduz a prosa imprecisa.

### 6. Superfícies irreconciliáveis por merge naive — VERIFICADO

O verificador publica invariantes mutuamente destrutivas sob resolução single-side:

- **ours/theirs no argparse** (crossing #3): ours mantém `required=True` mas com `choices=("export","args","bare")` e `default="bare"` — **deleta os 7 estágios envp/bounds**; `--stage envp-pos` vira invalid-choice e todo o runner novo falha no argparse (falha loud, mas a suite inteira perde o gate). theirs mantém os 6 estágios + `default="bare0"` mas **restaura `default=0`** — reabre n-ERR1-1 silenciosamente: o offset volta a ser opt-in e a semântica pré-fix fica alcançável em qualquer chamada sem flag. Nenhum dos dois é correto; só a união é.
- **fixtures** (mesmo dialeto em 6 hunks): HEAD testa `verify(bad,"bare",0)` (estágio antigo + offset), theirs testa `verify(bad,"bare0")` (estágio novo + sem offset). ours-pick mantém a suite verde **enquanto dropa a cobertura das novas pernas** — o sentido perigoso de resolução: verde por scope-shrink, não por correção (n-EGC-5).
- **pin call sites** (mesmo padrão em 4 arquivos): HEAD tem `--from-offset 0`, theirs tem `--stage bare` — a união precisa dos dois blocos de args; cada lado sozinho perde uma hardening.

## Findings

| ID | sev | site | evidência | disposição |
|---|---|---|---|---|
| m-EGC-1 | m | `tools/check-boot-smoke.sh` :837, :876, :944 | três chamadas `verify-echo-readback.py` sem `--stage` vinculam o default mutável (`bare`→`bare0`→`envp-recover` entre #2/#3/#5); um lane futuro de estágio que esqueça o default (ou um cherry-pick do runner sem o verificador) rebaixa a perna envp-recover e as duas chamadas de verdict ao scope 6-leg mais fraco e ainda sai 0 | fix: `--stage` explícito nas 3 chamadas; pin `defect_n_egc1_*` fica verde quando aterrissa |
| m-EGC-2 | m | `tools/verify-echo-readback.py` argparse + `tools/test-verify-echo-readback.py` + `kernel/tests/r01a-host/src/r_{echo_readback_r1,tcg_echo_readback,post_wavec_corr2_runner,rev_tcg_echo_readback_1}.rs` | ambas as ordens de merge conflitam (18/14 arquivos); ours-pick restaura `default=0` (reabre n-ERR1-1) ou deleta estágios; theirs-pick dropa `required=True`; a resolução correta é união semântica + port de call sites — exige julgamento, não clerk | fix: lane de integração resolve por união (demonstrado no scratch; ver §4); o review branch carrega os pins que vigiariam a resolução |
| n-EGC-3 | n | `kernel/tests/r01a-host/src/r_echo_bounds.rs:88`, `r_echo_envp_argc0.rs:115`, `tools/test-verify-echo-readback.py` (11 chamadas 2-arg) | no topo impl a tolerância offsetless ainda está viva e 2 call sites + 11 fixtures a exercem; na superfície composta (offset mandatório) falham em argparse/TypeError — dead-on-arrival sem port | fix: adicionar `--from-offset 0` / terceiro arg nos mesmos call sites (port demonstrado no scratch) |
| n-EGC-4 | n | 12 arquivos census (`r_audit_merge10..14`, `r_rev_*`, `r_echo_*`) + TRACK-U + lib.rs MODS/ROWS | ambos os stacks bumpam o mesmo literal 435→436/437 e inserem na mesma posição sorted; composto=439; re-aims equal-or-greater colidem textualmente mas semanticamente convergem | fix: recount corretivo no merge (scratch conferiu 439) |
| n-EGC-5 | n | `tools/test-verify-echo-readback.py` hunks 32/77/86/105 | ours-pick nos hunks de fixture mantém a suite verde enquanto rebaixa a cobertura dos estágios novos (testa `"bare"` em vez de `"bare0"`/`"envp-recover"`) — sharpness perdida sem redness | fix: tomar theirs + port dos offsets; nunca ours |

## Limites de alcance honestos desta review

- Nenhum run QEMU TCG nesta review — evidência = seriais committed re-verificadas + replay de merge em scratch + gates locais. GitHub Actions indisponível (billing, conhecido); gates locais são a evidência.
- O "composed tip" do §4 é um scratch descartável que prova a **existência** da resolução correta — não um deliverable; a lane de integração real faz a mesma resolução.
- m-EGC-1/m-EGC-2 são severidade *m* porque nenhuma cabeça sozinha está errada: o drift é correto-por-convenção em cada stack, e o crossing exige julgamento apenas quando aterrissa.

## Gates

Verbatim no sidecar `kernel/logs/solo-integration/rev-echo-gate-chain.cmd.txt`: host suite (baseline `6843` no topo + pins desta review), fixtures Python, ABI freeze, re-verifies ×3 seriais, replay de merge simA/simB. Expected-red: os pins `defect_n_egc1/2/3` falham nominalmente enquanto o crossing não aterrissa nesta superfície.
