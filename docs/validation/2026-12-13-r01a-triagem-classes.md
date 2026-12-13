# Triagem das falhas host-suite r01a (2026-12-13)

Resultado apos correcoes (2.a corrida completa): 14658 ok / 1463 falhas (22 corrigidas, 0 novas).

Fonte: `cargo test --lib` da suite r01a-host no worktree `lane/triage`
(base `1e5fcdd2c`). Resultado: 14637 ok / **1484 falhas** / 19 ignorados
(log: `/home/user/runs/triage-full.log`; classificador:
`/home/user/runs/triage-classify.py` + `triage-final.py`, fora do repo).
A clone nao e shallow nesta worktree (`git log -S` funciona).

## Contagens por classe

| Classe | Descricao | N |
|---|---|---|
| (a) COUNT/CENSUS | `assert_eq` de contagens (recount, census, LoC, linhas de ledger) | 521 |
| (b) GIT-SCOPE | `merge-base`/`git diff`, zero_production_bytes, scope_* | 114 |
| (c) TEXT-NEEDLE | agulha/ancora/ledger em fontes ou docs (inclui 369 que lem texto via helpers `read_anchor`/`between`/`flat`) | 791 |
| (d) COMPORTAMENTAL | executam logica real e falham em asserção de valor | 18 |
| (d') DRIVER EXTRAIDO | `r_ext_vcpu_init`/`r_ext_vmcs_state`: extraem fonte do kernel para um driver compilado | 15 |
| (e) ENV | ficheiros/ancoras ausentes | 25 |
| **Total** | | **1484** |

Notas: em (b), 69+4+4+7 falhas sao `merge-base failed/empty` (refs
`origin/waveN/integration` inexistentes fora de um merge commit) — estruturalmente
impossiveis nesta clone. A heuristica separa (d) de (c) por analise do corpo
do teste (e helpers chamados) a procura de leitura de fontes/git.

## Falhas comportamentais (d) — veredictos

Nenhum defeito real encontrado: todas sao STALE-TEST (fixture desatualizada
face a uma mudanca de producao intencional). Todas re-alinhadas com nota
"Re-aim (orch4-triage)", salvo (d').

| Teste(s) | Veredicto | Evidencia | Acao |
|---|---|---|---|
| 12 testes MSI-X `r_w14_virtio_msix` (3), `r_rev_w14_virtio_msix::msix_decide_*`, `r_w11_virtio_blk`, `r_w12_virtio_net`, `r_w13_virtio_rng`, `r_w19_rng_bind`, `r_w15_net_bind`, `r_w14_virtio_blk_e2e`, `r_{corr,rev}_w14_virtio_blk_e2e::eventidx_*`, `r_rev_w14_virtio_blk_e2e::notify_decode_*`, `r_rev_w13_virtio_rng` (Disabled em vez de Inject/Masked) | STALE-TEST | `30062b651` (fix-w25-virtio-dev, F-VD-4): `msix_decide` exige `PCI_COMMAND_BUS_MASTER` (`vmm_smoke/src/virtio/pci.rs:1467`); fixtures so ativavam IO\|MEM | fixtures passam a ativar BUS_MASTER (`r31_2::program_bars` + 8 ficheiros) |
| `r32_1::device_cfg_refuses_an_inactive_working_entry` | STALE-TEST | `a23a635b2` (F-VIO-1): revoke liberta o slot, handle passa a `CapPlumbing` em vez de `Unknown` (ambos recusam) | esperado atualizado |
| `virtio_tests::handoff::revocation_lawful_order_enforced` | STALE-TEST + poluicao de tabela global | mesmo `a23a635b2` (`DeviceNotFound`); outro teste regista BDF 0:0:4.0 sem revogar -> `DuplicateBdf` conforme a ordem | BDF distinto (0:0:5.0) e aceita DeviceInactive\|DeviceNotFound |
| `r36_8::r36_8_second_bind_same_index_deduped` | STALE-TEST | `4d0bd03ab` (F-PCI): MSI bind valida o indice contra a contagem declarada via ECAM | fixture semeia MCFG+shadow como `r36_3` |
| `r38_3::r38_3_pick_greatest_admitted_member_table` | STALE-TEST | `dd71ad8b4` (F-SHR-4): `iomem_chunk_size_bits` recusa (assert) phys fora da grelha 4 KiB | asserção passa a esperar panic |
| `r41_corr::stale_window_defect_shape_demonstrated` | STALE-TEST | `017b4523c` (F-DMA-6): segunda janela diferente da `WindowConflict` | esperado atualizado |
| `r_ext_vmcs_state::{live_capture..., lifecycle_with_nmi...}` | STALE-TEST | F-VXD-6 / `4763440fd`: retire do RIP passou a ser o ultimo passo, apos captura de sregs | ordem das asserçoes invertida; 2 passam |
| (d') 12 em `r_ext_vcpu_init` + `all_prior_graph_products...` | STALE-TEST (harness) | driver extraido nao compila: `VM_GUEST_RFLAGS_RESERVED` e campos `vmcs`/`regs` de `VcpuBackendState::Vmx` ja nao existem | **nao corrigido**: exige reescrever o extrator |

Observacao de risco (nao corrigida, fora do ambito): `device_cfg` resolve o
handle por indice cru da tabela de handoff (`kernel/src/cap/space.rs:5073`).
Como o slot e agora reutilizavel apos revoke (`a23a635b2`), um handle
revogado e nao limpo da CDT poderia resolver outro dispositivo registado no
mesmo slot. Depende de a revogacao da cap invalidar o handle na CDT (nao
verificado aqui) — merece auditoria.

## Recomendacao para as classes de bookkeeping

* **(b) 114**: `merge-base failed/empty` (84) e `zero_production_bytes`/`scope_*`
  comparam com refs de merge (`origin/waveN/integration`) que nao existem fora
  do merge commit: estruturalmente quebradas na CI. Recomenda-se marca
  `#[ignore]` condicionada (skip quando a ref nao resolve) ou mover para um job
  que corre so no merge commit.
* **(a) 521**: recounts (`kernel/src recount drifted` 108, `defect-site census`
  50, `TRACK-U row census` 43) derivam de um unico valor vivo; re-aim
  mecanico por script (regenerar literais) ou substituir por faixa/monotonia.
  Familia `pins::census_is_live` incluida.
* **(c) 791**: ~72 sao "U-ledger row follows"/"LAST decl at lib.rs"/"unexpected
  mod after": o ledger/`lib.rs` ganhou linhas posteriores (ex.: `w25-audit-tlb-liveness`);
  basta uma whitelist partilhada (uma edicao, ~70 testes). O resto sao pins de
  texto de fonte; baixa prioridade, re-aim por familia quando a producao
  estabilizar.
* **(e) 25**: ancoras `fn serve(`/`register_vfs` movidas (r28_2, u6): re-aim de ancora.
