# Dashboard — 10/12/2026 (orch3)

## Passo 0 — ambiente e gate de referência @ `e6112a403`

- Disco: 4,1 GB → 32 GB livres antes do build (após o build: 27 GB). Removidos 64 worktrees de `wt/` (auditoria: todos limpos e com HEAD publicado; nenhum ramo apagado) e os `target/` órfãos do `solo-integration`.
- QEMU 8.2.2 e OVMF presentes; sudo não foi necessário. KVM: SIM por ACL (`leonardo` tem rw em `/dev/kvm`; o utilizador não está no grupo `kvm`).
- Gate `tools/check-boot-smoke.sh --keep` (CARGO_TARGET_DIR=`target-boot`, JOBS=3): BOOT-FAIL (exit 2). Build frio ~62 s; boot parou no banner `veridian shell (u4)` sem prompt, com `[CONSOLE] ERR streak suppressed=1165`, e silêncio até ao timeout de 900 s. Reproduz localmente a assinatura P0 do CI.
- Leitura do fio + código: a shell bloqueia em `fs_open("tmpfs")` no arranque do `rc` (`u26_rc_boot`), antes de imprimir “tmpfs epoch bound” — o tmpfs já tinha registado antes da shell. Hipóteses para a L6/L11: HELLO ao tmpfs sem resposta do provider, ou deadline de 0,4 s/guest distorcido sob TCG; discriminadores: contadores no `fs_open` e variante `-icount`.
- ESP guardado em `target/runs/boot-smoke-20261210-091556/esp`; artefactos em `target-boot/`.
- L9: `tools/boot-campaign.sh` + `tools/with-qemu-slot.sh` em `orch3/lane9-ci` @ `bbf9ffb1e` (commit e push feitos), com pré-voo de artefactos para `--esp` (o smoke volta a montar o ESP a partir de `CARGO_TARGET_DIR` a cada boot).
- Campanha N=3 sobre o ESP do gate (`boot-campaign.sh --esp … --timeout 180`, slot 3): 0/3 pass; as três falhas são `banner-no-prompt+busy-streak` (suppressed 952/910/1279), todas a parar no banner sem “tmpfs epoch bound”. Com o gate, são 0/4 boots locais no pin — determinístico neste host, contra 45/46 no CI da família. Sumário: `target-boot/campaigns/e6112a403525-20261210-093348/campaign-summary.txt`. Passo 0.4 continua aberto pelo gate (vermelho = P0 conhecido, dono L6).

## Batch 1 — checkpoint 1 @ `16b0ba382` (após merges, pré-dashboard)

- Smoke do tip: campanha N=3 `--esp` slot 3 TCG-local (`target-boot/campaigns/16b0ba38240d-20261210-102725`): 0/3 pass, 3× `banner-no-prompt+busy-streak` = P0 conhecido (dono L6); sem reversão. Runtime = base `5eb7e7b75` (merges só docs).
- Entrou L5 `orch3/lane5-bridge`@`0ea2ed18d` → merge `717ed3fee` (mapa bridge Task 5.1; sem runtime).
- Entrou L15 `orch3/lane15-kvm`@`aebc605cd` → merge `09fa06dd0` (KVM smp1/2/4: APs online limpos, P0 reproduz em KVM; defeito irqchip L9 registado).
- Entrou L17 `orch3/lane17-docs`@`75f5bb896` → merge `16b0ba382` (QUICKSTART + snapshot aceitação; CI success run 48523866406).
- Não entrou L7 `orch3/lane7-sec`@`2c1aa7aaf` (kernel 7.1): sem veredito L8 (intake vazio @`522c011cb`) e CI run 48520418652 failure com logs ilegíveis (403) — review L8 pedida, ramo intacto.
- L2 Task 2.2: **APPROVED opção A** — `disk:` persistente novo, ordem dados→superblock, perna D3/blk sem ops novas, VRD1FS read-only intocado; 2.3 = núcleo+testes → domínio → costura shell com L1 → 2 boots com L9. Ramo L2 não mergeado (wip; boot fresco 2.1 pendente de disco).
- Bloqueadores: disco 1,1G livres (< limiar 5G) impede builds/boots frescos em todas as lanes bloqueadas; P0 L6 aberto; batch0 L9 (`098131fb7`, campanha+slot) por integrar.

## Sessão 12/12 — lotes 2 e 3 (arquitecto, contentor 4 vCPU, sem KVM)

- Lote 2 (`3593db326`, `1101b2af5`): entraram 12 ramos de docs/ferramentas (L1, L2, L3 `pm/lifecycle-boot.sh`, L4, L8, L9 `--accel kvm` + campanha + slots, L10, L11, L12, L15, L16 construtor do payload Linux, L18) e a L14 (r01a metade B: 77 pins realinhados, cada um verificado no código).
- Lote 3 (`5da00d111`, `2aefb30b2`, `752a82a5b`): L7 `map_page_no_flush` sob `PAGE_TABLE_EDIT_LOCK` (leo7 F-5). Revisão L8: APPROVE com 3 ajustes (comentário PML4 504, `debug_assert` no `_locked`), aplicados. Gate: smoke PASS TCG-local na árvore integrada. `KERNEL_SRC_LOC` realinhado 177_389 → 177_458.
- Não entrou: `orch3/lane6-boot` (contadores de diagnóstico; P0 em curso).
- Em curso: L6 P0 (Opus), L1 defeitos de input, L2 núcleo de persistência, L12 `assistant` em boot (Sonnet).
- P0 neste contentor: o smoke da L7 passou à primeira (o P0 reproduzia-se no host dos lanes com host parado).

## Sessão 12–13/12 — lotes 4 a 7 (arquitecto)

- Lote 4 (`574c036e9`): L2 `crates/blkfs-core` (FS persistente, 16 testes host; overwrite in-place não atómico, documentado).
- Lote 5 (`e7fc55b4d`, `3943317ff`): L12 `assistant` responde em boot (`--with-assistant`, 512 MiB, `[ASK] t1 emitted=80`, TCG-local). L2 `disk:` persistente: domínio `blkfs`, lease HELLO…CLOSE no `vfs_server` (autorizado pelo utilizador), driver blk já não lapsa o pull de quem tem a sessão por um op estrangeiro recusado (contrato D3 emendado). Gate: smoke + `--disk-probe write` + `--disk-probe read` no mesmo disco, PASS ×3.
- Lote 6 (`7d3fd5339`): **P0 corrigido** (L6, F-L6-TICK-STARVE): o one-shot do LAPIC era reprogramado em cada troca e nunca disparava → relógio parado. Base 0/5 vs correção 10/10 sob `-icount shift=2`; 20/20 TCG normal.
- Lote 7 (`cec0ef82a`): L1 defeitos de input D1–D5 + Ctrl-C em `run` (crate `line-edit`, 19 testes host; provas de input no smoke). O gate apanhou uma regressão de integração: `shell.elf` recusado (`staging demand 96 exceeds declared span 1340..1435`) — janela alargada para 1340..1445. Smoke ainda exigia provas de edição no modo `--disk-probe` — corrigido. Gate PASS ×3.
- Em curso: L3 ciclo de vida (tabela de processos reciclável; 20 ciclos exit BOOTED), L8 suíte r01a não compila no topo + triagem A, L9 regressão `-icount` do P0, L1 sessão interativa (`tools/interactive-session.sh`).
- Lote 8 (`a75164f7c`): L3 ciclo de vida BOOTED — tabela de processos do `pm` deixou de ser append-only (o 14.º spawn falhava); 20/20 ciclos exit, 20/20 run+kill, esgotamento → `pool-exhausted` tipado → kill → respawn OK; `--lifecycle-probe` no smoke.
- Lote 9 (`6e1deee42`): L1 `tools/interactive-session.sh` + `docs/INTERACTIVE-SESSION.md` (critério 2 pronto para o utilizador). Gate: prova de input 4 falhou 1/2 (Enter aparentemente perdido após rajada de 300 bytes) — intermitência registada, entregue à L1.
- Lote 10 (`a38fdd579`): L8 — suíte r01a volta a compilar (`--no-run` compilava o alvo não-teste onde o espelho de `create_kernel_thread` divergia; produção intocada); falhas 1531 → 1494, nenhuma nova. Candidatos a regressão real por verificar: `badge_zero_census` (7 vs 6 detentores de badge 0), `fix_ld1_initramfs_map_rolls_back`, `r2_reap_drains_orphans`.
- **Campanha L10 no topo `a75164f7c` (P0 + disk: + input + ciclo de vida): 18/20 boots PASS (90%), TCG-local**, 2 falhas com assinatura `other` (run-003, run-006) por classificar. Resumo e TSV em `docs/validation/l10-campaign-1213/`. Ainda não é o "boot fiável" do critério 1.

## Fecho da sessão autónoma (13/12, 05:3x UTC)

A segunda janela de 5 h esgotou-se por volta das 03:30 UTC; os subagentes pararam a meio:
- L1 — intermitência da prova de input 4 (Enter perdido após rajada de 300 bytes): não começou a sério.
- L8 — verificação dos 3 candidatos a regressão (Opus, só leitura): sem relatório.
- L9 — `--qemu-extra` / `--p0-icount` (regressão do P0 sob `-icount shift=2`) e CI: edição a meio no worktree, sem commit.
- L10 — campanha concluída (acima); relatório escrito pelo arquitecto.
Próximas prioridades: classificar as 2 falhas da campanha (run-003/006), a prova de input 4, os 3 candidatos da L8, a regressão `-icount` no CI, `host.yml` a correr em `integration-next` (hoje só corre em main/master/hoplite/**), e a sessão interativa humana (critério 2) com `tools/interactive-session.sh`.

## Sessão 13/12 (tarde) — lote 11 (orch4, contentor 4 vCPU, sem KVM)

- Entraram (ramo `claude/project-thread-9hmt9a`, PR para `integration-next`): P8 — item 5 da leo7 Phase 8 (modelo R2 `cas_or_classify_progress` com o teste do cenário 12 estrito outra vez, 300/300; `cld` no `vmexit_stub`; clobbers r8/r10 em `vcpu_run`/`vm_reset`); r01a — os 3 candidatos da L8 eram pins/fixtures obsoletos, realinhados (`docs/validation/2026-12-13-r01a-candidatos.md`); input — prova 4 não reproduzida em 7 boots, teste host do burst+Enter e nota (`docs/validation/2026-12-13-input-burst.md`); CI — `host.yml` corre em push para `integration-next`.
- Correção do arquitecto: `check-boot-smoke.sh --lifecycle-probe` saía com 1 (sem veredicto) depois de "lifecycle-probe PASS" já em `31004839c` — o `hello` do próprio probe contava como linha estranha no censo do `ps`, e a função do censo devolvia ≠0 sob `set -e`+`pipefail`. Agora PASS.
- Gate: smoke PASS ×4, `--lifecycle-probe` PASS; **campanha N=20 no topo `49c13f57f`: 20/20 PASS (100 %), TCG-local**, `docs/validation/orch4-campaign-1213/`. A r01a completa: só as 2 falhas esperadas `zero_unowned_production_bytes` a mais antes do merge.
- Abertos: as 2 falhas `other` da campanha L10 não reapareceram (logs no host antigo); prova de input 4 continua sem reprodução.

## Sessão 13/12 (noite) — lote 12 (orch4)

- Entraram: triagem r01a por classes (18 falhas de comportamento, todas fixtures obsoletas, corrigidas; `docs/validation/2026-12-13-r01a-triagem-classes.md`); erros de `disk:` legíveis na shell + `--disk-probe errors`; `help`/`usage:` coerentes com os comandos reais; `--svc-kill-probe` (o pm recusa matar serviços com `not-spawned`, a shell continua usável); **segurança: handle `VirtioDevice` antigo resolvia o dispositivo novo depois de o slot da tabela de handoff ser reutilizado** (resíduo F-VIO-1) — agora recusado em `device_cfg`, `msi_bind`, portas DMA e `SYS_VIRTIO_*` (`docs/validation/2026-12-13-handle-dispositivo.md`).
- Gate: smoke ×2, `--lifecycle-probe`, `--svc-kill-probe`, `--disk-probe` write→read (e errors→read) no mesmo disco: PASS; abi-freeze PASS; campanha N=20 em `13b96da40`: 20/20; r01a 1480 → 1444 falhas, nenhuma nova de conteúdo.

## Sessão 13–14/12 (madrugada) — lotes 13 a 15 (orch4) e fecho

- Lote 13: ESP byte-a-byte reproduzível (`/Brepro /debug:none` no UEFI, tar com mtime/dono fixos; `tools/check-repro.sh` PASS, 48 artefactos idênticos entre dois target dirs) — critério 9; corrida real de 2 produtores no anel RX da consola corrigida (try-lock + re-verificação do LSR) e matcher da prova de input 4 robusto a linhas intercaladas.
- Lote 14: `--soak-probe [N]` + feature `soak-counters` (opt-in). **Fuga real: cada spawn consome ~42 KiB do Untyped de spawn e nunca devolve (bump allocator) → ~55 spawns por boot.** PMM, registos, threads e linhas do pm ficam estáveis.
- Lote 15: proposta `docs/design/2026-12-14-reclamacao-untyped.md`; passo 1 (rewind de sub-Untypeds sem filhos, kernel, 6 testes host) integrado. Passo 2 (pm com sub-Untyped por banda) funciona — `--soak-probe 50` com tolerância 0 PASS, 100 spawns — mas exige permitir retype de Untyped aninhado, o que contraria 2 pins de segurança; **fica fora do ramo à espera de decisão do Leo** (patch em `/mnt/project-files/veridian/2026-12-14-untyped-passo2-pm.patch`).
- Gate final no topo: smoke, `--lifecycle-probe`, `--svc-kill-probe`, disk write→read, abi-freeze PASS; campanha N=20 em `cee0ac5da`: 20/20.
- Próximos: decisão sobre o passo 2; prova de input 4 sob carga continua sem reprodução; critério 2 (sessão humana) com `tools/interactive-session.sh`; famílias de pins de contabilidade (ver triagem por classes).

## Sessão 14/12 (manhã) — lote 16 (orch4)

- Passo 2 da reclamação do Untyped integrado com aprovação do Leo (`a87bcbd1d`): sub-Untyped por banda no pm; braço `CapType::Untyped` do retype limitado a count=1 e size_bits 12..=22; os 2 pins de segurança passam a exigir esse limite.
- Endurecimento: um sub-Untyped já não pode ser retipado noutro Untyped (`nested Untyped retype refused`, profundidade 1), com 3 testes host.
- Testes: extractor do `r_ext_vcpu_init` alinhado com a imagem de backend viva; 15 testes VMX/SMP reais voltam a passar (closures de entrega re-pinadas por F-IRQ-7 e pela imagem INIT).
- **Bug real encontrado pelo soak longo:** o pm atribuía o pid 119 (= `SPAWN_OP_ERR`, 0x77) e 120 (= `SPAWN_OP_DONE`, 0x78); o pid é a palavra 0 de cada linha do stream STATUS/LIST, por isso o `wait` desse processo dava `lapsed`. Determinístico (`--soak-probe 60` e `100` falhavam sempre no pid 119). Correção em `pm/src/proc_table.rs`: os pids saltam os valores sentinela (118 → 121); teste `pids_never_collide_with_pull_sentinels`.
- Gate: smoke, `--lifecycle-probe`, abi-freeze PASS; **`--soak-probe 100` PASS (200 spawns, PMM/registos/bandas iguais, 0 B de Untyped por spawn)**; **campanha N=50 em `b6546f778`: 50/50 PASS, TCG-local** (`docs/validation/orch4-campaign-1214/`) — critérios 1 e 8 com evidência numa campanha única de 50. r01a: 1453 → 1435 falhas, nenhuma nova de conteúdo.
- Próximos: critério 2 (sessão humana do Leo); famílias de pins de contabilidade; prova de input 4 sem reprodução.

## Sessão 14/12 (fim da manhã) — lote 17 (orch4, autonomia)

- Consola interativa (critério 2): depois do prompt, o smoke passou de 674 para 92 linhas; o `[AI-DAEMON]` deixou de repetir telemetria e política a cada iteração (só imprime na primeira vez e quando muda) e os traços por tecla do `[CONSOLE]` passam a 1, 2, 4, 8… com `count=N`. Nenhum marcador do harness foi retirado.
- SMP: `tools/check-boot-smoke.sh --smp N` (opt-in, o default continua 1). Com 2 e 4 CPUs os APs arrancam (`online_mask=0xf`) e o smoke passa (`docs/validation/2026-12-14-smp-boot.md`). **Mas nenhum trabalho corria nos APs**: o daemon tentava migrar o twin recetor, bloqueado em `recv`, e o kernel recusava cerca de 1400 vezes. Agora migra o twin trabalhador (sempre Ready), pela cap própria, com backoff; o trabalhador corre no AP1 (`docs/validation/2026-12-14-smp-carga.md`). Colocar threads novas no CPU menos carregado partiu o boot com 4 CPUs (corridas latentes nos servidores de arranque): fica como auditoria separada.
- Limpeza: 5 scripts de rascunho órfãos removidos da raiz.
- Gate: smoke (1 e 4 CPUs), `--lifecycle-probe`, abi-freeze PASS; `--smp 4 --soak-probe 100` PASS; campanha N=20 em `992d63f16`: 20/20; r01a 1430 falhas, nenhuma nova.
- Próximos: auditoria SMP dos servidores de arranque (para colocar threads nos APs); critério 2 com o Leo.

## Sessão 25/12 — orch5: funcionalidades

- **Critério 2 validado pelo Leo** (sessão interativa feita à mão; testemunho, sem transcrição no repositório). `docs/ALPHA-ACCEPTANCE.md` atualizado nas linhas 1–5, 7 e 8 com a evidência já registada. Continuam por fechar: 9 (integração da reprodutibilidade e E2E como gate obrigatório) e 10 (declaração de segurança do caminho demonstrado).
- Foco novo: funcionalidades. Lanes em curso (`orch5/*`): `net` (virtio-net, DHCP, ping, DNS, TCP), `exec` (programas a partir de `disk:`), `ux` (histórico, Tab, disco persistente na sessão interativa, `&`/`jobs`), `time` (relógio real, `date`, `sleep`, `uptime`).
