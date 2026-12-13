# r01a — candidatos a regressão real (L8): triagem (2026-12-13)

Ramo `lane/r01a` (base `integration-next` @ `31004839c`). Comando: `R01A_HOST_REPO_ROOT=... RUST_MIN_STACK=16777216
cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib <filtro>` com cwd fora do repo
(com cwd na raiz, `.cargo/config.toml` provoca E0152 `duplicate lang item`). Classe de evidência: TESTED (host).

| Teste | Classificação | Evidência | Acção |
|---|---|---|---|
| `r_door2_r1_rev1::badge_zero_census` (7 != 6) | STALE | 7.º `service: Some(DomainServiceSpec` = `blkfs` (`init/src/loader.rs:3586`), acrescentado em `d98d83d77` (L2 2.3). Claims-free como tmpfs (`requests = &[]`); os sítios de mint de `DOMAIN_SERVICE_REGISTRY_SLOT`/`CHILD_CSPACE_REGISTRY_SLOT` continuam 2 (sem novo caminho de mint). | Re-aim 6 -> 7 + `"blkfs"` na lista de nomes; comentário actualizado. |
| `r_fix_w25_loader::fix_ld1_initramfs_map_rolls_back` | STALE | `kernel/src/loader/mod.rs:~470-498`: o rollback continua a fazer `unmap_page` das `mapped` páginas; `50f6792d0` (F-VSM-REV-2) içou o VA para `rv`, trocou `let _ =` por `match` + `retry_vspace_shootdown`. Propriedade preservada (reforçada). | Re-aim do needle para `let rv = ...`, `.unmap_page(VirtAddr(rv))`, `retry_vspace_shootdown(`. |
| `r_class2_r2_corr::r2_reap_drains_orphans` (+ `r2_unbind_drains_orphans`, `r2_orphan_churn_leak_free`) | STALE (fixture do harness) | `kernel/src/cap/space.rs:5660-5690` (gate de contagem de vectores MSI via `door_cfg_read`, `4d0bd03ab`, 09/10) correcto; o fixture do teste não semeia MCFG/shadow ECAM -> limite 0 -> `Invalid("MSI table index exceeds...")`. Mesma cura que `f1664e260` fez a `r36_3`. | `MsiFixture` semeia MCFG + shadow (MSI-X 0x7F = 128 vectores; o pin de churn usa `table_index` 0..79). |

Defeitos reais de produção: nenhum; produção intocada. Restantes falhas dos mesmos módulos
(`merged_tip_census`, `fix_audit_pin_untouched_and_flips`, `fix_findings_verbatim` x2) já falhavam antes (verificado com stash) e ficam fora deste âmbito.
