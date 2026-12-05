# Trabalho local recuperado

[Guia](README.md) · [Relatório original](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/report)

Os nove snapshots abaixo contêm as alterações locais por guardar encontradas na recuperação. Foram mantidos como branches para preparar a sua revisão e integração. Os ficheiros e índices dos worktrees originais permanecem intactos.

| Frente | Snapshot | Branch original | Commit do snapshot |
|---|---|---|---|
| Rede e persistência/VFS na cópia de auditoria | [`recovery/2026-10-31/worktree/windows-veridian-os-audit`](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/worktree/windows-veridian-os-audit) | `solo-integration` | [`960fab604c64`](https://github.com/cinelelo-droid/veridian-os/commit/960fab604c641e144e73b45a9b4aa217d06f3f79) |
| Execução de programas pelo VFS | [`recovery/2026-10-31/worktree/windows-lane20`](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/worktree/windows-lane20) | `lane/20-vfs-exec` | [`5c05aee646d1`](https://github.com/cinelelo-droid/veridian-os/commit/5c05aee646d16aa530c63d4cc454b123bba89f19) |
| Carregamento de executáveis e chamadas de sistema | [`recovery/2026-10-31/worktree/windows-lane11`](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/worktree/windows-lane11) | `lane/11-exec-loader` | [`159807f53e69`](https://github.com/cinelelo-droid/veridian-os/commit/159807f53e6979ee1cc15fab6a06b95e7ae32eed) |
| Escalonamento e SMP | [`recovery/2026-10-31/worktree/windows-lane10`](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/worktree/windows-lane10) | `lane/10-sched-smp` | [`a5257550ea3c`](https://github.com/cinelelo-droid/veridian-os/commit/a5257550ea3c95a0dcafde06c1c82649eb75ce45) |
| DMA, IOMMU e invariantes de isolamento | [`recovery/2026-10-31/worktree/windows-dma-iommu-hardening`](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/worktree/windows-dma-iommu-hardening) | `agent/dma-iommu-hardening` | [`5ee90ea08b72`](https://github.com/cinelelo-droid/veridian-os/commit/5ee90ea08b72d7d5f73c890cc6d2e4e1e00c5e4f) |
| Inferência LLM nativa e modelos de demonstração | [`recovery/2026-10-31/worktree/windows-aud055-lifetime`](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/worktree/windows-aud055-lifetime) | `solo-integration` | [`740217a4cab0`](https://github.com/cinelelo-droid/veridian-os/commit/740217a4cab0b7d897cec9176988e383d7bb4541) |
| Visão e OCR | [`recovery/2026-10-31/worktree/windows-vision-ocr`](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/worktree/windows-vision-ocr) | `vision/ocr-service` | [`ddf1241bc29b`](https://github.com/cinelelo-droid/veridian-os/commit/ddf1241bc29b3dc6d9308ba452140b52083228d7) |
| IPC externo e evidência E2E | [`recovery/2026-10-31/worktree/wsl-ext-ipc-e2e`](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/worktree/wsl-ext-ipc-e2e) | `feat/ext-ipc-e2e` | [`4467ab9958f1`](https://github.com/cinelelo-droid/veridian-os/commit/4467ab9958f1cc4f70959b55e30de388c68f10ca) |
| Temporização ACPI/HPET na cópia antiga do WSL | [`recovery/2026-10-31/worktree/wsl-veridian-r02bi3af0-grok`](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/worktree/wsl-veridian-r02bi3af0-grok) | `r02bi3af0w-pm-timer` | [`4e8a6f5b8064`](https://github.com/cinelelo-droid/veridian-os/commit/4e8a6f5b806444fa57570ece6c1fde13d6e6eccb) |

## Versão local divergente

- [`recovery/2026-10-31/branches/windows-audit/solo-integration`](https://github.com/cinelelo-droid/veridian-os/tree/recovery/2026-10-31/branches/windows-audit/solo-integration) — [`d24b341bc4fc`](https://github.com/cinelelo-droid/veridian-os/commit/d24b341bc4fcc3c657722c4283df3bc7002153a3). Preserva a versão local do clone de auditoria, para comparação com a linha de integração correspondente.

## Checkpoints históricos

Os snapshots dos 17 worktrees cujo Git original desapareceu, os checkpoints automáticos, o stash e as versões de ficheiros soltas foram transferidos para tags de arquivo. A [família recovery](archive/recovery.md) contém os nomes originais, os hashes e as tags de destino.

A recuperação original documenta dois ficheiros temporários de mensagens de commit que já não existiam. Os checkpoints afetados mantêm `.veridian-recovery-missing.json` com essa informação.
