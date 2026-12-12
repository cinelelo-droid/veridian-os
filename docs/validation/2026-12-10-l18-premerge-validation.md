# L18 — Procedimento de validação pré-merge (orch3)

Validador pré-merge da sessão orch3 (`docs/orchestration/2026-12-10-plano-v2.md`
§4, L18; regras R1–R6 do plano v1 §1, orçamento §3.5, propriedade §6).

**A L18 nunca faz merge em `integration-next`. Só o arquitecto integra**
(`AGENTS.md` §3.1). A L18 faz merges de ensaio em ramos de scratch, constrói,
corre o smoke ×3, classifica cada corrida e reporta ao arquitecto.

## 0. Pré-condições (todas as corridas)

```bash
df -h /    # >= 8 GB livres para construir/arrancar; < 8 GB parar builds+boots
           # e reportar; < 5 GB parar tudo e reportar (plano-v2 §0.6)
git -C /home/leonardo/veridian-os fetch origin
export CARGO_TARGET_DIR=/home/leonardo/veridian-os/target-boot
export CARGO_BUILD_JOBS=3
```

- Target de grupo: `target-boot` (L6, L9, L10, L11, L18, L12, L15 — plano v1 §3.5).
  Esperar pelo lock do cargo: no máximo 3 builds host-wide.
- QEMU só pelo slot 4 da L18: `tools/with-qemu-slot.sh 4 <comando>`
  (wrapper `flock /tmp/veridian-qemu-4.lock`). **Nota de estado:** em
  2026-12-10 o wrapper existe apenas no ramo `orch3/lane9-ci` (`098131fb7`),
  ainda não integrado no tip `5eb7e7b75` de `integration-next`; até lá usar
  o equivalente directo do plano v1 §3.5:
  `flock /tmp/veridian-qemu-4.lock <comando>`. Nunca QEMU fora do slot.
- `RUN_ROOT` distinto por corrida (o smoke usa `RUN_ROOT` ou
  `$project_root/target/runs`, `tools/check-boot-smoke.sh:97` no tip).

## 1. Merge de ensaio (scratch, nunca em integration-next)

Para cada ramo candidato anunciado (branch + SHA registados):

```bash
git -C /home/leonardo/veridian-os worktree add /tmp/l18-<cand-sha8> <integration-next-tip>
git -C /tmp/l18-<cand-sha8> merge --no-ff <cand-sha>
```

- Conflitos → veredicto `BLOCKED-CONFLICT`: listar ficheiros e nº de blocos,
  **não resolver** por conta própria, reportar ao arquitecto.
- Merge limpo → registar o SHA do merge de ensaio; é esse SHA que se constrói
  e se arranca. Tree de scratch em `/tmp`, removida após o relatório
  (`git worktree remove --force /tmp/l18-<...>`) só depois de guardar os logs.

## 2. Build + smoke ×3

```bash
# 1ª corrida: constrói (build frio ~62 s medido no passo 0) e arranca; --keep guarda o ESP
RUN_ROOT=/tmp/l18-runs/run1 tools/with-qemu-slot.sh 4 \
  tools/check-boot-smoke.sh --keep --log /tmp/l18-runs/run1/serial.log
# 2ª e 3ª: reutilizam o ESP guardado pela 1ª
RUN_ROOT=/tmp/l18-runs/run2 tools/with-qemu-slot.sh 4 \
  tools/check-boot-smoke.sh --skip-build --esp <esp-da-run1> --log /tmp/l18-runs/run2/serial.log
RUN_ROOT=/tmp/l18-runs/run3 tools/with-qemu-slot.sh 4 \
  tools/check-boot-smoke.sh --skip-build --esp <esp-da-run1> --log /tmp/l18-runs/run3/serial.log
```

`tools/check-boot-smoke.sh` (tip `5eb7e7b75`): exit 0 = PASS (marcadores
`U3WIRE`, prompt `veridian> `, `ls`/`ps`, `run bye 7`, recusa tipada de
`run nosuchprobe`, sem linhas proibidas); exit 2 = BOOT-FAIL; exit 3 =
HARNESS-FAIL (ambiente/build, antes de haver evidência de boot).

## 3. Classificação de cada corrida (plano-v2 §2)

| Classe | Assinatura | Efeito |
|---|---|---|
| PASS | exit 0 | conta para aprovação |
| P0 conhecido | banner `veridian shell (u4)` sem prompt + `[CONSOLE] ERR streak suppressed≈897–1000` (bloqueio em `fs_open("tmpfs")`, `shell/src/main.rs:1201` no rc) | pré-P0: não bloqueia; pós-P0: bloqueia |
| Nova | qualquer outro exit 2: outra ausência de marcador, linha proibida (`FATAL`/`PANIC`/`FAIL`), hang/panic diferente, probe falhado (`shell_probe_fail=…`) | **bloqueia** — guardar log completo |
| Harness | exit 3 (build/tooling/disco/slot timeout) | sem veredicto sobre o candidato; corrigir o ambiente e repetir |

Evidência de runtime aceite enquanto o P0 estiver aberto (plano-v2 §2):
(a) tcg-smoke do CI no SHA pushed do candidato, rotulado **TCG-CI**; ou
(b) smoke local sob KVM quando o `--accel kvm` da L9 (`098131fb7`, ainda não
integrado) entrar, rotulado **KVM-local**. Depois de o P0 entrar, o smoke
TCG local volta a ser obrigatório. Classes de evidência só: IMPLEMENTED /
BUILT / TESTED / BOOTED / INTERACTIVELY VALIDATED (`AGENTS.md` §2) — um
HARNESS-FAIL ou um disco cheio não é evidência nenhuma.

## 4. Relatório ao arquitecto (por candidato)

```
candidato: <branch>@<sha>   base: integration-next@<sha>   merge-ensaio: <sha>
build: PASS/FAIL (comando, duração)   slot: 4   target: target-boot
run1: PASS|P0|NEW|HARNESS  log=<path>  (TCG-local|TCG-CI|KVM-local)
run2: …                    log=<path>
run3: …                    log=<path>
veredicto: APPROVE-READY | BLOCKED-CONFLICT | BLOCKED-NEW-SIGNATURE | INCONCLUSIVE-P0
```

`APPROVE-READY` exige merge limpo + build verde + 3× PASS, ou (pré-P0)
3× PASS/P0-conhecido com pelo menos o tcg-smoke de CI verde no SHA do
candidato. A decisão de merge é sempre do arquitecto.

## 5. Baseline do tip de integration-next — 2026-12-10 (1ª ronda L18)

- Tip: `integration-next@5eb7e7b75055fd71a5abf2e8cb93f2a86705855b`
  (fetch feito; `tools/with-qemu-slot.sh` e `tools/boot-campaign.sh`
  **ausentes** no tip — só existem na L9, `098131fb7`).
- **Build e boots NÃO executados:** `df -h /` = 951 MB–1,1 GB livres
  (99% de uso), abaixo do limiar de paragem total de 5 GB (plano-v2 §0.6).
  Corroboração independente: a mensagem de `098131fb7` (L9) regista a mesma
  paragem («host disk fell to 1.5G free (<5G Plano v2 s0.6 stop)»); os
  worktrees das lanes 1/3/4/8/9/14 ocupam ~4,9 GB cada um.
- O `git worktree add` completo da L18 falhou com ENOSPC a escrever os
  binários tracked em `kernel/logs/r20-8/esp/…` e `kernel/logs/r21-2/…`;
  a worktree da L18 ficou em sparse-checkout (`tools/ docs/ .github/`, 39 MB)
  só para esta documentação. Antes da 1ª validação real é preciso:
  (a) libertar ≥8 GB (decisão do arquitecto — a L18 não apaga trabalho de
  outras lanes); (b) `git sparse-checkout disable` na worktree da L18.
- Baseline smoke ×3 no tip: **por executar** — repetir §0–§2 com a árvore
  limpa no tip quando o disco permitir. Nenhuma classe de evidência acima
  de IMPLEMENTED pode ser declarada para esta ronda.
