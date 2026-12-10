# AGENTS.md — Baseline da orquestração orch3 (Native Alpha)

**Leitura obrigatória para todos os agentes antes de planear, alterar ou
rever trabalho.** Este ficheiro, em `integration-next`, substitui para a
orquestração orch3 a indicação de baseline do `AGENTS.md` de
`solo-integration` (BASE-01). Documento de governação: o prompt
"VeridianOS — Chief Architect & 9-lane orchestrator / Native Alpha".

## 1. Linha de integração e porquê

| Item | Valor |
|---|---|
| Ramo de integração | `integration-next` |
| SHA de partida (pin) | `11936d924c` (merge do port leo7, 08/12/2026) |
| Ramos de lane | `orch3/lane1-shell` … `orch3/lane9-ci`, todos criados a partir do pin |
| Ramo predefinido do GitHub | `solo-integration` — **não é a base desta orquestração** |

Factos medidos (10/12/2026) que decidem a escolha:

- `integration-next` contém todo o `alpha/integration` (que é seu
  antecessor) e a linha Wave 1. É a única família que **arranca até à
  shell** em QEMU/TCG: `tools/check-boot-smoke.sh` PASS (prompt `veridian>`,
  `ls`, `ps`, `run bye 7`, `run nosuchprobe`).
- `solo-integration` separou-se em `e34950b1f` (05/09/2026) e tem 985
  commits próprios. No topo `b7e0cbf0c` **não arranca**: o kernel entra em
  pânico a carregar o `init` (`INIT_HEAP` de 2 MiB excede o limite de 512
  páginas do loader; correção no ramo `claude/fix-init-heap-boot`, que só
  devolve o `init` ao estado anterior — continua sem chegar à shell).
- Merge de ensaio `solo-integration` → `integration-next`: 58 ficheiros em
  conflito, ~339 blocos, concentrados no núcleo do kernel
  (`syscall/mod.rs` 81, `scheduler.rs` 49). **Não fazer merge em bloco.**
  O trabalho útil do solo entra por ports seletivos (secção 4).

## 2. Estado de partida (evidência, não opinião)

| Gate | Estado no pin | Notas |
|---|---|---|
| Boot smoke TCG (`tools/check-boot-smoke.sh`) | **BOOTED, intermitente** | CI da família `integration-next`/`alpha/*` desde 01/12: 45 sucessos / 1 falha / 2 cancelados. A falha: banner `veridian shell (u4)` sem prompt, `[CONSOLE] ERR streak suppressed=897` (run 48066270212, mesma árvore que passou noutro run). As restantes falhas de dezembro noutros ramos eram regressões reais ou de infraestrutura, não esta intermitência. |
| Suíte host r01a | **vermelha (preexistente)** | 1474 falhas no pin; maioria pins de censo desatualizados, não classificados. |
| Shell interativa com input humano | não demonstrado | só sessões por script |
| Repetição / soak (5/5) | não executado | |
| `assistant` (IA) no guest | recusado no spawn | `[loader] memory grant provisioning failed` |
| Linux driver domain | bloqueado | sem KVM nos ambientes conhecidos |

Classes de evidência (usar só estas): IMPLEMENTED — BUILT — TESTED —
BOOTED — INTERACTIVELY VALIDATED.

## 3. Regras de integração

1. Cada lane trabalha **só** no seu ramo `orch3/laneN-*` (ou num ramo
   derivado `orch3/laneN-*/<tópico>`). Lanes nunca fazem merge em
   `integration-next`; só o arquitecto integra, com `merge --no-ff`.
2. **Gate de runtime:** qualquer alteração que mude comportamento em
   runtime (kernel, init, serviços, shell, bootloader) só entra com o
   tcg-smoke verde — CI (`.github/workflows/tcg-smoke.yml` corre em
   qualquer push) ou execução local registada com SHA e log.
   Enquanto o P0 da Lane 6 não estiver fechado, um vermelho deve ser
   classificado (assinatura do bloqueio intermitente conhecido vs falha
   nova) antes de qualquer decisão.
3. **Sem testes de contagem de strings como evidência.** Testes que contam
   ocorrências de texto no código não substituem testes de comportamento e
   não justificam um merge. Quando uma alteração quebrar um pin de censo
   existente, realinhá-lo com nota `Re-aim (<lane>): a -> b` no mesmo merge.
4. Uma lane sem trabalho útil fica parada e reporta; não produz trabalho de
   enchimento.
5. Nada é declarado a funcionar sem a classe de evidência correspondente.

## 4. Lanes e tarefas iniciais

**Plano em vigor — sessão longa de 10/12/2026 (≥ 6 h):**
[`docs/orchestration/2026-12-10-plano-v2.md`](docs/orchestration/2026-12-10-plano-v2.md)
— regras de duração, gate de runtime até o P0 ser corrigido, filas de 5–6
tarefas por lane (1–18), reserva global e checkpoints. Substitui as tarefas
iniciais abaixo e as secções 2, 4, 5 e 7 do plano v1
([`2026-12-10-plano.md`](docs/orchestration/2026-12-10-plano.md)), cujas regras
R1–R6, orçamento de recursos e propriedade de ficheiros continuam em vigor.

| Lane | Ramo | Tarefa inicial (prioridade) | Âmbito de ficheiros |
|---|---|---|---|
| 1 Shell | `orch3/lane1-shell` | P1: sessão interativa com input real (serial/teclado) robusta; line editing; produzir evidência de sessão humana reproduzível. Avaliar o port do line editing/CSI do solo (`e058254b6`). | `shell/`, `console/` |
| 2 VFS | `orch3/lane2-vfs` | P1: round-trip escrita/leitura observado em boot e persistência via virtio-blk após reinício. Avaliar o resolve engine do solo (`ef8fb9464`) contra o existente. | `vfs_server/`, `tmpfs/`, `crates/*vfs*`, `crates/tmpfs-core` |
| 3 Processos | `orch3/lane3-proc` | P1: caminho kill/terminate observado em boot; limpeza de recursos. Avaliar ports do solo: admissão de spawn (`kernel/src/sched/spawn.rs`), restart-safety do registry, libertação de IRQ na morte de thread (`4531a4be9`). | `pm/`, `registry/`, `kernel/src/sched/` (coordenar com L6/L7) |
| 4 Linux boot | `orch3/lane4-linuxboot` | P2: inventário de bloqueios até `/init` e preparação testável; validação marcada BLOCKED sem KVM. Reaproveitar o inventário B1–B10 do solo (`7434df9c5`). | ficheiros do driver domain Linux, `tools/run-qemu-linux-kvm.sh` |
| 5 Bridge | `orch3/lane5-bridge` | P2: contrato vbridge só com consumidor real; avaliar o `shared/src/vbridge_contract.rs` do solo. Coordena com L4. | `shared/src/vb*`, bridge |
| 6 Boot | `orch3/lane6-boot` | **P0: bloqueio intermitente antes do prompt** (~1 em 46 no CI). Reproduzir em ciclo TCG, encontrar a causa raiz, corrigir; depois campanha 5/5 e 20/20. Também o spam `[TLB] stale-sweep ring full`. | `console/`, `kernel/src/` conforme a causa |
| 7 Segurança | `orch3/lane7-sec` | P1: port leo7 itens 4–5 (`map_page_no_flush` sob `PAGE_TABLE_EDIT_LOCK`; modelo R2 `cas_or_classify_progress`), ver `docs/PORT-FROM-LEO7-PHASE8.md`; F-GC-2 perna remota. | `kernel/src/mm/vmm.rs`, `kernel/src/iommu/`, `kernel/src/arch/x86_64/bootstrap_slot.rs` |
| 8 Verificação | `orch3/lane8-verify` | P1: pôr o gate host r01a verde — classificar as 1474 falhas (pin obsoleto vs defeito real), realinhar o que for obsoleto, abrir tarefa para cada defeito real. Rever as contribuições da L7. | `kernel/tests/r01a-host/` |
| 9 CI | `orch3/lane9-ci` | P2: campanha de repetição automatizada (N boots por SHA com taxa de sucesso), tcg-smoke como verificação obrigatória de `integration-next`, imagem reproduzível. | `.github/workflows/`, `tools/` |

Fonte de ports: `solo-integration` @ `b7e0cbf0c` fica **congelado como
fonte** (não apagar, não integrar em bloco). Cada port cita o commit de
origem e passa pelas regras da secção 3.

## 5. Critérios Native Alpha (do documento de governação, §8)

1 boot fiável · 2 shell interativa com input humano · 3 navegação e
leitura/escrita · 4 programas nativos · 5 ciclo de vida de processos ·
6 comunicação entre serviços · 7 fluxo repetível · 8 estabilidade em runs
repetidos · 9 builds reproduzíveis e regressões E2E automáticas ·
10 nenhum defeito crítico confirmado no caminho demonstrado.
No pin, nenhum está cumprido na íntegra (ver secção 2).
