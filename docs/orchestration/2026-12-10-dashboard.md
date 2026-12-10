# Dashboard — 10/12/2026 (orch3)

## Passo 0 — ambiente e gate de referência @ `e6112a403`

- Disco: 4,1 GB → 32 GB livres antes do build (após o build: 27 GB). Removidos 64 worktrees de `wt/` (auditoria: todos limpos e com HEAD publicado; nenhum ramo apagado) e os `target/` órfãos do `solo-integration`.
- QEMU 8.2.2 e OVMF presentes; sudo não foi necessário. KVM: SIM por ACL (`leonardo` tem rw em `/dev/kvm`; o utilizador não está no grupo `kvm`).
- Gate `tools/check-boot-smoke.sh --keep` (CARGO_TARGET_DIR=`target-boot`, JOBS=3): BOOT-FAIL (exit 2). Build frio ~62 s; boot parou no banner `veridian shell (u4)` sem prompt, com `[CONSOLE] ERR streak suppressed=1165`, e silêncio até ao timeout de 900 s. Reproduz localmente a assinatura P0 do CI.
- Leitura do fio + código: a shell bloqueia em `fs_open("tmpfs")` no arranque do `rc` (`u26_rc_boot`), antes de imprimir “tmpfs epoch bound” — o tmpfs já tinha registado antes da shell. Hipóteses para a L6/L11: HELLO ao tmpfs sem resposta do provider, ou deadline de 0,4 s/guest distorcido sob TCG; discriminadores: contadores no `fs_open` e variante `-icount`.
- ESP guardado em `target/runs/boot-smoke-20261210-091556/esp`; artefactos em `target-boot/`.
- L9: `tools/boot-campaign.sh` + `tools/with-qemu-slot.sh` em `orch3/lane9-ci` @ `bbf9ffb1e` (commit e push feitos), com pré-voo de artefactos para `--esp` (o smoke volta a montar o ESP a partir de `CARGO_TARGET_DIR` a cada boot).
- Campanha N=3 sobre o ESP do gate (`boot-campaign.sh --esp … --timeout 180`, slot 3): 0/3 pass; as três falhas são `banner-no-prompt+busy-streak` (suppressed 952/910/1279), todas a parar no banner sem “tmpfs epoch bound”. Com o gate, são 0/4 boots locais no pin — determinístico neste host, contra 45/46 no CI da família. Sumário: `target-boot/campaigns/e6112a403525-20261210-093348/campaign-summary.txt`. Passo 0.4 continua aberto pelo gate (vermelho = P0 conhecido, dono L6).
