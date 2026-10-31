# Recuperação do trabalho local do VeridianOS — 31/10/2026

[Guia atualizado dos branches e do arquivo](https://github.com/cinelelo-droid/veridian-os/blob/solo-integration/docs/branches/README.md). Os links dos snapshots abaixo usam hashes permanentes; os checkpoints históricos mantêm-se disponíveis nas tags de arquivo indicadas no guia.

Destino: [cinelelo-droid/veridian-os](https://github.com/cinelelo-droid/veridian-os). Email dos novos commits de salvaguarda: `cinelelo@gmail.com`.

Foram identificadas 50 localizações do VeridianOS no Windows e Ubuntu/WSL. A pesquisa percorreu os diretórios acessíveis da unidade C:, incluindo pastas ocultas, temporárias, OneDrive, clones, worktrees e arquivos Git. Diretórios protegidos pelo sistema operativo não puderam ser enumerados.

## Trabalho preservado

- 26 snapshots de ficheiros locais: 9 com alterações por guardar e 17 worktrees cujo diretório Git original já não existe.
- 7 ramos locais sem ramo correspondente no GitHub; 1 versão divergente preservada separadamente.
- 50 snapshots únicos recuperados de checkpoints Capy; o histórico de checkpoints Cline também foi preservado.
- 295 commits adicionais do histórico local, alcançáveis por 123 ramos de recuperação.
- Um stash local, incluindo os seus pais com estados do índice e ficheiros adicionais.
- Objetos locais soltos: 731 versões de ficheiros e 822 árvores de diretórios, na tag [`archive/2026-10-31/recovery/2026-10-31/unattached-objects`](https://github.com/cinelelo-droid/veridian-os/tree/archive/2026-10-31/recovery/2026-10-31/unattached-objects).

Os snapshots foram criados com índices Git independentes. Os ficheiros, índices, ramos ativos e stashes das pastas originais foram preservados. Os ramos de recuperação contêm trabalho em curso; não houve fusão automática com o ramo principal nem reescrita do histórico remoto. As exclusões de artefactos gerados constam do manifesto.

## Ficheiros auxiliares antigos em falta

Foram reconstruídas 41 mensagens auxiliares de commit a partir do histórico, com correspondência exata do SHA-1 original. Permanecem indisponíveis os seguintes ficheiros temporários do diretório Git original apagado:

- `.commit_msg_19_5.txt` — blob `2a4f76b394b88e7a0f0278073cf9361757d6605f`.
- `.commit_msg_19_2.txt` — blob `f682094caf39bdef1483b293a90c7b66b0c6c1e7`.

Os checkpoints afetados incluem `.veridian-recovery-missing.json`, com o nome e hash do ficheiro em falta. Os objetos de código, documentação e modelos das versões preservadas foram verificados quanto à disponibilidade.

## Localizações com snapshots

| Origem | Situação | Snapshot no GitHub |
|---|---|---|
| `C:\Users\leo1l\.codex\worktrees\ext-smp-concurrency\veridian-os` | Git original ausente | [windows-ext-smp-concurrency](https://github.com/cinelelo-droid/veridian-os/tree/7485f7476c74391c2d6ac2a2b70e3b0c53fd5649) |
| `C:\Users\leo1l\veridian-swe17-ring3-wt` | Git original ausente | [windows-veridian-swe17-ring3-wt](https://github.com/cinelelo-droid/veridian-os/tree/dbb7af604c2e691693a042c03f6f212ea8566680) |
| `C:\Users\leo1l\veridian-phase6-wt` | Git original ausente | [windows-veridian-phase6-wt](https://github.com/cinelelo-droid/veridian-os/tree/3b7bbddd60d1902d71c0c7fba3fc1b3072d02b2a) |
| `C:\Users\leo1l\veridian-phase5-merge-wt` | Git original ausente | [windows-veridian-phase5-merge-wt](https://github.com/cinelelo-droid/veridian-os/tree/b760e1963b47f7efe31db6f2481b5f54b9d1e586) |
| `C:\Users\leo1l\veridian-os-audit\source\veridian-os` | Alterações locais | [windows-veridian-os-audit](https://github.com/cinelelo-droid/veridian-os/tree/960fab604c641e144e73b45a9b4aa217d06f3f79) |
| `C:\Users\leo1l\Haze\repos\veridian-wt\lane20` | Alterações locais | [windows-lane20](https://github.com/cinelelo-droid/veridian-os/tree/5c05aee646d16aa530c63d4cc454b123bba89f19) |
| `C:\Users\leo1l\veridian-hardening-B-wt` | Git original ausente | [windows-veridian-hardening-B-wt](https://github.com/cinelelo-droid/veridian-os/tree/0da9488c9dea9e20e21b069541ae409e9bba9051) |
| `C:\Users\leo1l\veridian-hardening-A-wt` | Git original ausente | [windows-veridian-hardening-A-wt](https://github.com/cinelelo-droid/veridian-os/tree/f128bcb42c8001ff00948854845c4d448e79bc4d) |
| `C:\Users\leo1l\veridian-c3-guestctl-wt` | Git original ausente | [windows-veridian-c3-guestctl-wt](https://github.com/cinelelo-droid/veridian-os/tree/d510caa7d2023548c048f59dbe6e8542f17b9862) |
| `C:\Users\leo1l\veridian-c2-vfs-wt` | Git original ausente | [windows-veridian-c2-vfs-wt](https://github.com/cinelelo-droid/veridian-os/tree/bb3b7e4d5fc432be8cc6b2e91e6805e3e4f463c2) |
| `C:\Users\leo1l\veridian-c1-adapters-wt` | Git original ausente | [windows-veridian-c1-adapters-wt](https://github.com/cinelelo-droid/veridian-os/tree/c2a85049148d52c11b340ea941ac8b1a2eb43a12) |
| `C:\Users\leo1l\Haze\repos\veridian-wt\lane11` | Alterações locais | [windows-lane11](https://github.com/cinelelo-droid/veridian-os/tree/159807f53e6979ee1cc15fab6a06b95e7ae32eed) |
| `C:\Users\leo1l\Haze\repos\veridian-wt\lane10` | Alterações locais | [windows-lane10](https://github.com/cinelelo-droid/veridian-os/tree/a5257550ea3c95a0dcafde06c1c82649eb75ce45) |
| `C:\Users\leo1l\Haze\repos\veridian-wt\dma-iommu-hardening` | Alterações locais | [windows-dma-iommu-hardening](https://github.com/cinelelo-droid/veridian-os/tree/5ee90ea08b72d7d5f73c890cc6d2e4e1e00c5e4f) |
| `C:\Users\leo1l\Haze\repos\veridian-wt\aud055-lifetime` | Alterações locais | [windows-aud055-lifetime](https://github.com/cinelelo-droid/veridian-os/tree/740217a4cab0b7d897cec9176988e383d7bb4541) |
| `C:\Users\leo1l\Haze\repos\cinelelo-droid\vision-ocr` | Alterações locais | [windows-vision-ocr](https://github.com/cinelelo-droid/veridian-os/tree/ddf1241bc29b3dc6d9308ba452140b52083228d7) |
| `/home/leo1l/veridian-r02bi3af0e-grok` | Git original ausente | [wsl-veridian-r02bi3af0e-grok](https://github.com/cinelelo-droid/veridian-os/tree/7489e3dd1e9af24b99d13ab5b3399f1a244686b3) |
| `/home/leo1l/veridian-r02bi3af-grok` | Git original ausente | [wsl-veridian-r02bi3af-grok](https://github.com/cinelelo-droid/veridian-os/tree/aad83b2fdbb507fae62514a5118fadd05453b8fc) |
| `/home/leo1l/veridian-r02b-ild-grok` | Git original ausente | [wsl-veridian-r02b-ild-grok](https://github.com/cinelelo-droid/veridian-os/tree/2580d90ea3d07fc25792e1629eea12cfb8c138ce) |
| `/home/leo1l/veridian-r02b-i3ar-grok` | Git original ausente | [wsl-veridian-r02b-i3ar-grok](https://github.com/cinelelo-droid/veridian-os/tree/ec93238e589f362719eab1c1dc6af5854c4c2ca7) |
| `/home/leo1l/repos/veridian-os` | Alterações locais | [wsl-ext-ipc-e2e](https://github.com/cinelelo-droid/veridian-os/tree/4467ab9958f1cc4f70959b55e30de388c68f10ca) |
| `/home/leo1l/veridian-r02bi3af0-clean` | Git original ausente | [wsl-veridian-r02bi3af0-clean](https://github.com/cinelelo-droid/veridian-os/tree/1c95e8ca11deed7f66beadebc44a1e9335a72d87) |
| `/home/leo1l/veridian-r02b-ilc-grok` | Git original ausente | [wsl-veridian-r02b-ilc-grok](https://github.com/cinelelo-droid/veridian-os/tree/b86ae33844dcf47d59145452defbd3608ca07d3c) |
| `/home/leo1l/veridian-r02bi3af0-grok` | Alterações locais | [wsl-veridian-r02bi3af0-grok](https://github.com/cinelelo-droid/veridian-os/tree/4e8a6f5b806444fa57570ece6c1fde13d6e6eccb) |
| `/home/leo1l/veridian-r02bi3af0w-clean` | Git original ausente | [wsl-veridian-r02bi3af0w-clean](https://github.com/cinelelo-droid/veridian-os/tree/4a62ea44ca14774dee922dcfcde1a41cbd7de3d1) |
| `/home/leo1l/veridian-r02b-i3ar2-grok` | Git original ausente | [wsl-veridian-r02b-i3ar2-grok](https://github.com/cinelelo-droid/veridian-os/tree/be912fb8a6b29ea4fb054689713c32c1d538bdab) |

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
