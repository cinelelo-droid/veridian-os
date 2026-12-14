# Estado da frente de trabalho — 2.ª sessão de 18/11/2026

Continuação de [status-2026-11-18.md](status-2026-11-18.md). Executor:
agente de desenvolvimento (solo). Ramo de referência: `solo-integration`
`beada4ab9a42d40a21b501592aa04f3e9c82b89b`.

## Entregas desta sessão

| PR | Frente | Estado |
|---|---|---|
| **#904** (existente, retomado) | `F-GC-2` IOPB live revoke | Rebased sobre a baseline pós-#901–#905; **MERGEABLE**. Gates re-executados (950 host + builds). Fecho mantém-se condicionado à prova SMP. |
| **#908** (novo) | BASE-01 / VAL-01 | Gates host/builds da baseline re-executados pelo orquestrador (948/0/19 + 19 doctests; dois builds Finished) + estado do CI classificado. |
| **#909** (novo) | `F-IRQ-11` (linha Wave 1) | Correção de produção retida publicada como draft contra `wave1/integration`; espelho host corrigido (E0599 preexistente); harness focado 7/7. Suite r01a bloqueada por memcg (~4 GiB; OOM SIGKILL). |
| **#910** (novo, solo) | `F-BH2-5` | `reclaim_bootloader_regions` no PMM + 3 testes host (suite 951/0/19). **Draft bloqueado**: exige smoke TCG; sem QEMU no ambiente. |

## Recomendação de disposição — PR #907

O ramo `hoplite/lepreon-d295756e--wave-kernel-window` diverge da baseline em
**milhares de commits** (merge-base `e34950b1f9e4`; ~3,5k patches não
contidos por `git cherry`): é uma linha Wave completa, não um tópico.
Rebase mecânico contra `solo-integration` não é executável nem útil:

1. O ownership do kernel window (F-BH2-1/F-BH2-2) **já está integrado**
   em solo via PR #902. O valor único do #907 são as correções de timer
   (primeiro shot LAPIC), bootcheck scratch-pool, `ipc_call` clobbers,
   ledger de exit status e spawn ACK single-write — todas com semântica
   de userland Wave que não existe em solo.
2. Recomendação: tratar como o PR #903 — **port direto auditável** dos
   commits identificados como únicos, sobre a baseline, após conciliação
   BASE-01; fechar o #907 como suplantado quando o port estiver validado.
3. O gate CI do head (exigido pelo próprio PR) está atualmente
   impossibilitado: os workflows falham em 1–4 s sem passos executados
   (classe infraestrutura/billing; ver registo de gates 18/11).

## CI — falha de infraestrutura confirmada

- Os três workflows (`host`, `tcg-smoke`, `abi-freeze`) falham em
  arranque (runs de 1–4 s, zero passos, logs expirados) em pushes/PRs de
  18/11 — incluindo o novo ramo `fix/sec01-irq11-mask-serialization`.
- Referência: 02/11 a mesma branch correu `tcg-smoke` 23m48s; o
  circuito funcionava. A falha atual não é do código.
- `solo-integration` mantém-se sem `.github/workflows/` — PRs contra
  esta baseline não disparam Actions; gates continuam manuais.

## Frentes acrescentadas (prosseguimento autónomo)

- **#912** (novo, Wave 1): heal `F-GC-1` — `PENDING_AFTER_SET` emitido
  exatamente uma vez por SYS_SEND entregue; pins do guestctl re-aimed;
  bloco duplicado do ledger AUDIT_FINDINGS removido (fixa os pins de
  contagem F-GC e F-IRQ-11); emenda sec.8 + rebake com
  `check-abi-freeze.sh` PASS. Preexistente descoberto: `r01b-runtime-ipc`
  bit-rotted no tip (20 erros na base).
- **INT-01**: triagem dos 69 PRs abertos em
  `docs/branches/triage-2026-11-18-open-prs.md` (entregue no PR #911);
  suplantados ancestry: #26/#29/#30/#31.

## Ambiente de autoria — limites ativos

- QEMU/KVM indisponível: gates de arranque não executáveis.
- memcg ~4 GiB (swap recusado): a lib-test r01a da linha Wave 1
  (rustc ~4,1 GiB RSS) não compila neste ambiente — a validação
  interrompida de 02/11 do F-IRQ-11 mantém-se aberta por este limite.
- A suite r01a da baseline Solo cabe nos limites (definida acima).
