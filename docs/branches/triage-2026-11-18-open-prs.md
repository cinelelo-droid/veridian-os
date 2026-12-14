# INT-01 — Triagem dos PRs abertos contra a baseline (18/11/2026, 2.ª sessão)

Estado: **primeira passagem documental** dos 69 PRs abertos. Referência:
`solo-integration` `beada4ab9a42d40a21b501592aa04f3e9c82b89b`. Método:
classificação pela base declarada de cada PR + `git cherry
origin/solo-integration origin/<head>` — a coluna "patches ≠ solo" conta
commits UPC com patch-id não contido na baseline; **não é trabalho a
portar**, é divergência de linha (os ramos Wave carregam a sua história
completa).

## Quadro

| PR | Aberto | Head | Base | Patches ≠ solo |
|---|---|---|---|---|
| 2 | 2026-09-28 | `devin/1790601984-echo-verifier` | hoplite/parion-f1e092d0 | 1250 |
| 3 | 2026-09-28 | `feat/echo-envp-argc0` | stacked on ##2 | 1251 |
| 4 | 2026-09-28 | `rev/echo-readback-r1` | stacked on ##2 | 1251 |
| 5 | 2026-09-28 | `feat/echo-bounds` | stacked on ##3 | 1252 |
| 6 | 2026-09-28 | `corr/echo-verifier-nits` | stacked on ##4 | 1252 |
| 7 | 2026-09-28 | `rev/corr-echo-verifier-nits` | stacked on ##6 | 1253 |
| 8 | 2026-09-28 | `rev/echo-bounds` | stacked on ##5 | 1253 |
| 9 | 2026-09-28 | `rev/echo-envp-argc0` | stacked on ##3 | 1252 |
| 10 | 2026-09-28 | `rev/echo-gate-chain` | stacked on ##5 | 1253 |
| 11 | 2026-09-28 | `corr/echo-bounds-m-eb1` | stacked on ##8 | 1254 |
| 12 | 2026-09-28 | `corr/echo-gate-defaults` | stacked on ##10 | 1254 |
| 13 | 2026-09-28 | `corr/bookkeeping-nits` | stacked on ##6 | 1253 |
| 14 | 2026-09-28 | `corr/echo-envp-argc0-nits` | stacked on ##9 | 1253 |
| 15 | 2026-09-28 | `rev2/corr-echo-bounds-m-eb1` | stacked on ##11 | 1255 |
| 16 | 2026-09-28 | `rev2/corr-bookkeeping-nits` | stacked on ##13 | 1254 |
| 17 | 2026-09-28 | `rev2/corr-echo-gate-defaults` | stacked on ##12 | 1255 |
| 18 | 2026-09-28 | `rev2/corr-echo-envp-argc0-nits` | stacked on ##14 | 1254 |
| 19 | 2026-09-28 | `corr2/echo-bounds-m-eb1-rev2` | stacked on ##15 | 1256 |
| 20 | 2026-09-28 | `corr2/echo-envp-argc0-nits-rev2` | stacked on ##18 | 1255 |
| 21 | 2026-09-28 | `corr2/bookkeeping-nits-rev2` | stacked on ##16 | 1255 |
| 22 | 2026-09-28 | `corr2/echo-gate-defaults-rev2` | stacked on ##17 | 1256 |
| 24 | 2026-09-28 | `feat/w1-reclaim-thread` | wave1/integration | 1272 |
| 26 | 2026-09-28 | `rev/w1-dma-unmap-tcg` | feat/w1-dma-unmap-tcg | 1259 |
| 29 | 2026-09-28 | `rev/w1-vmx-exec-kvm` | feat/w1-vmx-exec-kvm | 1258 |
| 30 | 2026-09-28 | `corr/w1-reclaim-thread` | rev/w1-reclaim-thread | 1259 |
| 31 | 2026-09-28 | `rev/w1-linux-guest-kvm` | feat/w1-linux-guest-kvm | 1259 |
| 32 | 2026-09-28 | `corr/w1-vmx-exec-kvm` | stacked on ##29 | 1259 |
| 33 | 2026-09-28 | `feat/w2-sharedframe-d1` | wave1/integration | 1285 |
| 109 | 2026-09-30 | `corr/w8-sparse-init-null` | wave1/integration | 1390 |
| 112 | 2026-09-30 | `vorflux/exp-cdt-revoke-ipc-waits` | wave1/integration | 1386 |
| 115 | 2026-09-30 | `vorflux/exp-irq-notification` | wave1/integration | 1397 |
| 117 | 2026-09-30 | `corr/w9-iommu-nested-shadow` | wave1/integration | 1401 |
| 134 | 2026-09-30 | `exp/fault-endpoints` | wave1/integration | 1424 |
| 147 | 2026-09-30 | `feat/e2e-guest-path` | wave1/integration | 1440 |
| 172 | 2026-10-01 | `feat/w13-pci-hostbridge` | wave1/integration | 1487 |
| 641 | 2026-10-07 | `rev/w25-sched-attr` | wave1/integration | 2523 |
| 652 | 2026-10-08 | `feat/w25-process-mrelease` | wave1/integration | 2566 |
| 659 | 2026-10-08 | `corr/w25-process-mrelease` | wave1/integration | 2590 |
| 661 | 2026-10-08 | `corr/w25-restart-syscall` | wave1/integration | 2598 |
| 662 | 2026-10-08 | `feat/w25-map-shadow-stack` | wave1/integration | 2591 |
| 663 | 2026-10-08 | `feat/w25-fchmodat2` | wave1/integration | 2600 |
| 665 | 2026-10-08 | `feat/w25-mount-setattr` | wave1/integration | 2599 |
| 697 | 2026-10-08 | `corr/w25-fspick` | wave1/integration | 2759 |
| 708 | 2026-10-08 | `feat/w25-heal-derived` | wave1/integration | 2776 |
| 716 | 2026-10-09 | `feat/w25-audit-mega2` | wave1/integration | 2843 |
| 719 | 2026-10-09 | `rev/w25-broker-dropbomb` | wave1/integration | 2837 |
| 756 | 2026-10-09 | `lane/w25-fix-component-parser` | wave1/integration | 2977 |
| 771 | 2026-10-09 | `corr/w25-fix-tlb-rev` | wave1/integration | 3019 |
| 775 | 2026-10-09 | `fix/w25-sched-smp` | wave1/integration | 3029 |
| 778 | 2026-10-09 | `fix/w25-irq-ipi` | wave1/integration | 3040 |
| 782 | 2026-10-09 | `fix/w25-vspace-memory` | wave1/integration | 3054 |
| 794 | 2026-10-10 | `lane/w25-audit-cap-lifecycle` | wave1/integration | 3103 |
| 799 | 2026-10-10 | `corr/w25-fix-vmx-worldswitch-rev` | wave1/integration | 3112 |
| 800 | 2026-10-10 | `corr/w25-fix-pmm-cdt-rev` | wave1/integration | 3118 |
| 829 | 2026-10-10 | `feat/corr-w25-u31-rev1` | wave1/integration | 3216 |
| 832 | 2026-10-10 | `feat/audit-sched` | wave1/integration | 3229 |
| 836 | 2026-10-10 | `corr/w25-io-amd` | wave1/integration | 3241 |
| 868 | 2026-10-11 | `corr/cvrev` | wave1/integration | 3321 |
| 879 | 2026-10-11 | `corr/w25-cap2` | wave1/integration | 3380 |
| 886 | 2026-10-11 | `rev/audit-mm` | wave1/integration | 3396 |
| 895 | 2026-10-12 | `devin/1791757642-e2e-userland-services` | wave1/integration | 3473 |
| 900 | 2026-10-12 | `devin/e2e-ipc-multiproc` | wave1/integration | 3491 |
| 904 | 2026-11-05 | `hoplite/lepreon-d295756e--boot-ownership--io-revoke` | TARGETS_SOLO | 2 |
| 906 | 2026-11-05 | `hoplite/lepreon-d295756e--boot-ownership--boot-files--grant-scan--registry-recovery` | TARGETS_SOLO | 4 |
| 907 | 2026-11-05 | `hoplite/lepreon-d295756e--wave-kernel-window` | TARGETS_SOLO | 3509 |
| 908 | 2026-11-18 | `vibe/baseline-gates-6b84c7` | TARGETS_SOLO | 2 |
| 909 | 2026-11-18 | `fix/sec01-irq11-mask-serialization` | wave1/integration | 3494 |
| 910 | 2026-11-18 | `fix/pmm-bootloader-reclaim` | TARGETS_SOLO | 1 |
| 911 | 2026-11-18 | `vibe/session-status-6b84c7` | TARGETS_SOLO | 2 |
## Conclusões de triagem

1. **Cadeia echo (#2–#22, 21 PRs)**: pilha de revisões/correções
   encadeada na raiz do PR #2 (base real `hoplite/parion-f1e092d0`,
   linha Wave; ~1250 patches de divergência). Os `rev*` são PRs de
   registo de veredictos (sem código a integrar) e cada `corr*` fecha os
   achados do veredicto imediatamente anterior. Disposição: reconciliar
   **raiz primeiro** (#2) na sua linha; os descendentes seguem a pilha.
   Nenhum membro é portável isoladamente para `solo-integration`.
2. **Linha Wave direta (37 PRs)**: bases `wave1/integration`
   (p.e. #24, #33) ou bases de ramos feat/rev intermédios. Verificação
   por `git merge-base --is-ancestor` contra `origin/wave1/integration`:
   **#26, #29, #30 e #31 são ancestry-contidos** (os respetivos alvos
   #23/#27/#28/#25 já tinham sido merge) — classe
   **suplantado/fechável por registo**, sem port necessário. #24
   (reclaim-thread) e #33 (sharedframe-d1) têm apenas **2 e 3 patches**
   fora de `wave1/integration` — port pequeno, após gates.
3. **Targets Solo (6 PRs)**: a frente imediata. #904/#906/#908/#910/#911
   desta e da sessão anterior, mais o **#907** (~3,5k patches; ver
   recomendação de port direto no ponto de situação da sessão).
4. **Nenhum PR aberto é byte-suplantado em solo** além dos já
   registados (#907 parcialmente, pelo ownership integrado via #902);
   não foi encontrada duplicação direta para fechar.

## Ação recomendada (ordem)

1. Merge/retoma dos targets Solo: #904 (espera SMP), #906 (aguarda
   gates), #908/#911 (docs), #910 (aguarda smoke TCG).
2. Port direto auditável do delta útil do #907 (ver doc da sessão 2).
3. Reconciliação da raiz echo (#2) na linha parion/hoplite com os seus
   gates; só depois os escalares da pilha (#3→#22) por ordem de
   dependência.
4. Wave-line: fechar por registo os suplantados (#26, #29, #30, #31);
   portar os 2–3 patches únicos de #24/#33 com gates; os restantes
   seguem a conciliação BASE-01 da linha Wave.

Esta triagem não analisa conteúdo nem re-executa gates — para isso, cada
PR continua a exigir o seu próprio registo de validação (critério 8 do
AGENTS.md).
