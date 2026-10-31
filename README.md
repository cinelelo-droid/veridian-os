# Recuperação do trabalho local do VeridianOS — 31/10/2026

Destino: [cinelelo-droid/veridian-os](https://github.com/cinelelo-droid/veridian-os). Email dos novos commits de salvaguarda: `cinelelo@gmail.com`.

Foram identificadas 50 localizações do VeridianOS no Windows e Ubuntu/WSL. A pesquisa percorreu os diretórios acessíveis da unidade C:, incluindo pastas ocultas, temporárias, OneDrive, clones, worktrees e arquivos Git. Diretórios protegidos pelo sistema operativo não puderam ser enumerados.

## Trabalho preservado

- 26 snapshots de ficheiros locais: 9 com alterações por guardar e 17 worktrees cujo diretório Git original já não existe.
- 7 ramos locais sem ramo correspondente no GitHub; 1 versão divergente preservada separadamente.
- 50 snapshots únicos recuperados de checkpoints Capy; o histórico de checkpoints Cline também foi preservado.
- 295 commits adicionais do histórico local, alcançáveis por 123 ramos de recuperação.
- Um stash local, incluindo os seus pais com estados do índice e ficheiros adicionais.
- Objetos locais soltos: 731 versões de ficheiros e 822 árvores de diretórios, em `recovery/2026-10-31/unattached-objects`.

Os snapshots foram criados com índices Git independentes. Os ficheiros, índices, ramos ativos e stashes das pastas originais foram preservados. Os ramos de recuperação contêm trabalho em curso; não houve fusão automática com o ramo principal nem reescrita do histórico remoto. As exclusões de artefactos gerados constam do manifesto.

## Ficheiros auxiliares antigos em falta

Foram reconstruídas 41 mensagens auxiliares de commit a partir do histórico, com correspondência exata do SHA-1 original. Permanecem indisponíveis os seguintes ficheiros temporários do diretório Git original apagado:

- `.commit_msg_19_5.txt` — blob `2a4f76b394b88e7a0f0278073cf9361757d6605f`.
- `.commit_msg_19_2.txt` — blob `f682094caf39bdef1483b293a90c7b66b0c6c1e7`.

Os checkpoints afetados incluem `.veridian-recovery-missing.json`, com o nome e hash do ficheiro em falta. Os objetos de código, documentação e modelos das versões preservadas foram verificados quanto à disponibilidade.

## Localizações com snapshots

| Origem | Situação | Snapshot no GitHub |
|---|---|---|
| `C:\Users\leo1l\.codex\worktrees\ext-smp-concurrency\veridian-os` | Git original ausente | [windows-ext-smp-concurrency](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/orphan/windows-ext-smp-concurrency) |
| `C:\Users\leo1l\veridian-swe17-ring3-wt` | Git original ausente | [windows-veridian-swe17-ring3-wt](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/orphan/windows-veridian-swe17-ring3-wt) |
| `C:\Users\leo1l\veridian-phase6-wt` | Git original ausente | [windows-veridian-phase6-wt](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/orphan/windows-veridian-phase6-wt) |
| `C:\Users\leo1l\veridian-phase5-merge-wt` | Git original ausente | [windows-veridian-phase5-merge-wt](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/orphan/windows-veridian-phase5-merge-wt) |
| `C:\Users\leo1l\veridian-os-audit\source\veridian-os` | Alterações locais | [windows-veridian-os-audit](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/worktree/windows-veridian-os-audit) |
| `C:\Users\leo1l\Haze\repos\veridian-wt\lane20` | Alterações locais | [windows-lane20](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/worktree/windows-lane20) |
| `C:\Users\leo1l\veridian-hardening-B-wt` | Git original ausente | [windows-veridian-hardening-B-wt](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/orphan/windows-veridian-hardening-B-wt) |
| `C:\Users\leo1l\veridian-hardening-A-wt` | Git original ausente | [windows-veridian-hardening-A-wt](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/orphan/windows-veridian-hardening-A-wt) |
| `C:\Users\leo1l\veridian-c3-guestctl-wt` | Git original ausente | [windows-veridian-c3-guestctl-wt](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/orphan/windows-veridian-c3-guestctl-wt) |
| `C:\Users\leo1l\veridian-c2-vfs-wt` | Git original ausente | [windows-veridian-c2-vfs-wt](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/orphan/windows-veridian-c2-vfs-wt) |
| `C:\Users\leo1l\veridian-c1-adapters-wt` | Git original ausente | [windows-veridian-c1-adapters-wt](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/orphan/windows-veridian-c1-adapters-wt) |
| `C:\Users\leo1l\Haze\repos\veridian-wt\lane11` | Alterações locais | [windows-lane11](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/worktree/windows-lane11) |
| `C:\Users\leo1l\Haze\repos\veridian-wt\lane10` | Alterações locais | [windows-lane10](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/worktree/windows-lane10) |
| `C:\Users\leo1l\Haze\repos\veridian-wt\dma-iommu-hardening` | Alterações locais | [windows-dma-iommu-hardening](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/worktree/windows-dma-iommu-hardening) |
| `C:\Users\leo1l\Haze\repos\veridian-wt\aud055-lifetime` | Alterações locais | [windows-aud055-lifetime](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/worktree/windows-aud055-lifetime) |
| `C:\Users\leo1l\Haze\repos\cinelelo-droid\vision-ocr` | Alterações locais | [windows-vision-ocr](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/worktree/windows-vision-ocr) |
| `/home/leo1l/veridian-r02bi3af0e-grok` | Git original ausente | [wsl-veridian-r02bi3af0e-grok](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/orphan/wsl-veridian-r02bi3af0e-grok) |
| `/home/leo1l/veridian-r02bi3af-grok` | Git original ausente | [wsl-veridian-r02bi3af-grok](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/orphan/wsl-veridian-r02bi3af-grok) |
| `/home/leo1l/veridian-r02b-ild-grok` | Git original ausente | [wsl-veridian-r02b-ild-grok](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/orphan/wsl-veridian-r02b-ild-grok) |
| `/home/leo1l/veridian-r02b-i3ar-grok` | Git original ausente | [wsl-veridian-r02b-i3ar-grok](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/orphan/wsl-veridian-r02b-i3ar-grok) |
| `/home/leo1l/repos/veridian-os` | Alterações locais | [wsl-ext-ipc-e2e](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/worktree/wsl-ext-ipc-e2e) |
| `/home/leo1l/veridian-r02bi3af0-clean` | Git original ausente | [wsl-veridian-r02bi3af0-clean](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/orphan/wsl-veridian-r02bi3af0-clean) |
| `/home/leo1l/veridian-r02b-ilc-grok` | Git original ausente | [wsl-veridian-r02b-ilc-grok](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/orphan/wsl-veridian-r02b-ilc-grok) |
| `/home/leo1l/veridian-r02bi3af0-grok` | Alterações locais | [wsl-veridian-r02bi3af0-grok](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/worktree/wsl-veridian-r02bi3af0-grok) |
| `/home/leo1l/veridian-r02bi3af0w-clean` | Git original ausente | [wsl-veridian-r02bi3af0w-clean](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/orphan/wsl-veridian-r02bi3af0w-clean) |
| `/home/leo1l/veridian-r02b-i3ar2-grok` | Git original ausente | [wsl-veridian-r02b-i3ar2-grok](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/orphan/wsl-veridian-r02b-i3ar2-grok) |

## Ramos locais

| Cópia | Ramo | Resultado |
|---|---|---|
| windows-main | `agent/dma-iommu-hardening` | publish-original-branch |
| windows-main | `apex/e2e` | already-on-github |
| windows-main | `hoplite/parion-f1e092d0` | already-on-github |
| windows-main | `integration/native-alpha` | already-on-github |
| windows-main | `lane/01-shell-ux` | already-on-github |
| windows-main | `lane/02-vfs-storage` | already-on-github |
| windows-main | `lane/03-proc-ipc` | already-on-github |
| windows-main | `lane/04-linux-boot` | already-on-github |
| windows-main | `lane/05-linux-bridge` | already-on-github |
| windows-main | `lane/06-boot-platform` | already-on-github |
| windows-main | `lane/07-services` | already-on-github |
| windows-main | `lane/08-virtio-drivers` | already-on-github |
| windows-main | `lane/09-memory-mm` | already-on-github |
| windows-main | `lane/10-sched-smp` | already-on-github |
| windows-main | `lane/11-exec-loader` | already-on-github |
| windows-main | `lane/12-syscall-e2e` | already-on-github |
| windows-main | `lane/13-sec-remediation` | already-on-github |
| windows-main | `lane/14-sec-capiso` | already-on-github |
| windows-main | `lane/15-sec-syscall-ipc` | already-on-github |
| windows-main | `lane/16-sec-dma-iommu` | already-on-github |
| windows-main | `lane/17-ci-e2e` | already-on-github |
| windows-main | `lane/18-ci-repro` | already-on-github |
| windows-main | `lane/19-netd` | already-on-github |
| windows-main | `lane/20-vfs-exec` | publish-original-branch |
| windows-main | `solo-integration` | already-on-github |
| windows-main | `vision/ocr-service` | publish-original-branch |
| windows-audit | `solo-integration` | preserve-divergence |
| windows-audit | `wave1/integration` | already-on-github |
| wsl-main | `feat/ext-ipc-e2e` | publish-original-branch |
| wsl-main | `wave1/integration` | already-on-github |
| wsl-r02 | `master` | already-on-github |
| wsl-r02 | `r02bi3af0-hpet-prereq` | publish-original-branch |
| wsl-r02 | `r02bi3af0w-pm-timer` | publish-original-branch |
| wsl-reconstruct | `vfs-integration` | publish-original-branch |

## Verificação

Os ficheiros incluídos nos snapshots foram comparados com os respetivos índices independentes. Todos os objetos necessários aos pushes foram percorridos e lidos; não foram encontrados ficheiros acima do limite de tamanho aplicado nem credenciais nos padrões verificados. Não foram executados testes funcionais do sistema operativo, pois esta operação preserva versões locais em curso.

O `manifest.json` contém os caminhos originais, hashes, ramos de destino, proveniência dos checkpoints e exclusões. A confirmação final dos hashes publicados é guardada no relatório local da operação.
