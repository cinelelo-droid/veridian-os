# L7 Segurança — revisão 7.4 e estado 7.1 (2026-12-10, orch3)

Ramo: `orch3/lane7-sec` @ `5eb7e7b75` + este commit. Base: `origin/integration-next`.

## 7.4 — Os 2 commits de `alpha/l7-sec` (derivação do framebuffer)

Veredicto: **REJECT do merge do ramo; APPROVE do conteúdo (já integrado).**

- `e116af2e4` feat(cap): one framebuffer derivation; record the narrowing
  dependency — já está em `integration-next` como cherry-pick `0d1908c46`
  (trailer "(cherry picked from commit e116af2e4...)"). Patch-ids idênticos:
  `939f59ec841368a2c0f0fe51d2ccb89b0e2c15e7` nos dois.
- `3a81a53f4` fix(test): correct my own framebuffer-span expectation —
  cherry-pick `5da9e1638`, patch-id `50528d7e419aa9ebf46651a5aadd135a5d3169be`
  nos dois. Ambos são ancestores de `origin/integration-next`
  (`git merge-base --is-ancestor` = sim para os dois cherry-picks).

Razões para aprovar o conteúdo (revisão do código atual, não do ramo):

1. `derive_framebuffer_window` é hoje a única derivação
   (`kernel/src/platform/reserved_window.rs:201`): base alinhada para baixo,
   span cobrindo o buffer, comprimento floor power-of-two (F-CNODE-1-4),
   `None` para tamanho zero/overflow/sub-página. Consumidores: carve slot-21
   (`kernel/src/cap/space.rs:3470`) e hint de inventário
   (`kernel/src/main.rs:1441`) — publicado == declarado por construção.
2. O 2.º commit corrige a expectativa do próprio autor (span de 2 páginas
   = 0x2000) e adiciona o assert const de paridade de page-size em
   `cap/space.rs` — comportamento pinado, não contagem de strings nova.
3. O registo Display continua deliberadamente a 0x1000
   (`kernel/src/platform/wiring.rs:266-274`) com a dependência de duas lanes
   documentada no local (§9 de `docs/tracku/SEC02-RETYPE-DECL-COVERAGE.md`):
   consola reclama o Display -> registo adopta `_hint_len` -> `Exempt` do
   slot-21 passa a `RequireOwnership`. Mergear o ramo `alpha/l7-sec` outra
   vez duplicaria os dois commits (conflito certo em `cap/space.rs`,
   `reserved_window.rs`, `wiring.rs`).

Residual (não é deste par): o alargamento do registo Display continua por
fazer; `86c0d011c` (consola reclama Display) já entrou, mas
`wiring.rs:252-265` mantém a ordem documentada. Fica registado, sem dono
nesta fila.

## 7.1 — `map_page_no_flush` sob `PAGE_TABLE_EDIT_LOCK` (implementado)

- `kernel/src/mm/vmm.rs`: `map_page_no_flush` toma `PAGE_TABLE_EDIT_LOCK`
  ele próprio (como `map_page`); ordem CAP_SPACE -> EDIT -> PMM (o PMM é
  tomado dentro do walk em `alloc_table_journaled`/`rollback_install`).
  Novo `map_page_no_flush_locked` (pub(crate)) para quem já segura EDIT.
- `kernel/src/pci/ecam.rs`: `map_ecam_page` usa a variante `_locked` — o
  seu hold único gate->install->shootdown->rollback (VMM+EDIT) continua
  intacto; sem isto, o door passaria a auto-bloquear.
- Chamadores restantes (boot LAPIC/IOAPIC `mm/mod.rs`, HPET, AMD-Vi,
  VT-d) passam a instalar sob EDIT através do door, sem mudança de código.
- Doc de `table_at_mut` reescrita para a nova cobertura; pin
  `corr_rev3_coverage_contract_honest` realinhado com nota Re-aim (L7).
- Teste de comportamento: perna nova em `vmm::self_test` (corre em cada
  boot via `mm/mod.rs` step 7) — mapa via `map_page_no_flush` sob
  `VMM.lock()`, verifica `translate`, desmapa e liberta. Sem teste novo
  de contagem de strings (R2).
- Evidência: IMPLEMENTED. Build/boot locais bloqueados por disco (abaixo);
  runtime só via tcg-smoke do CI neste push (TCG-CI), a confirmar pelo
  arquitecto/L8 — pronto para revisão L8 neste estado.

Disco: `/` com ~1,6 GB livres a 2026-12-10 ~10h (limite plano-v2 s0.6:
<5 GB para tudo). Worktree esparso sem `kernel/logs` (4,9 GB tracked por
checkout) para caber. Sem builds/boots locais neste estado; evidência de
runtime via CI tcg-smoke do push (TCG-CI) quando aplicável.
