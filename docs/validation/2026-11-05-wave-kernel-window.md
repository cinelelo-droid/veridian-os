# BASE-01 / SEC-01 — port de ownership para a Wave 1

Seguimento dos checks do PR: [correções e gates ainda abertos](2026-11-05-pr907-ci.md).
Este registo abaixo preserva a campanha original e os respetivos SHAs.

Data: 05/11/2026. Linha de destino **`wave1/integration`**, separada da stack
Solo; não transporta a Wave inteira para `solo-integration`.
Base e módulos userland: `c1c46da607a1bdfb5a3d015860be15412c201089`.
Correção de kernel/boot: `b30f080e79396db4fe9a00d75b108c0c496374dd`.
Ramo: `hoplite/lepreon-d295756e--wave-kernel-window`.
Estado: **draft, gates de integração/boot ainda abertos**.

## Defeito demonstrado e port limitado

O log baseline mostra o depósito físico em `0x1800000`, mas a reserva PMM
continua `[0x200000, 0x2c3b000)`. A extensão ligada, transladada para a base
real, termina na página `0x423b000`: há **22 MiB** da imagem real além da
reserva fixa. Isso é evidência do ownership incorreto; não prova, sozinho,
que seja a causa do bloqueio antes da shell.

Foi adaptada a correção Solo do commit `18ac67d29`:

- Uma janela verificada inclui ficheiro, BSS com budget de 96 MiB e margem
  de alinhamento; o linker impõe esse budget.
- O firmware reclama a janela inteira numa alocação contígua por candidato,
  antes da cópia, evitando o estado parcial de `F-BH2-4`.
- As page tables e as reservas PMM usam a mesma extensão e a base real.
- `BootInfo` é escrito como valor completamente inicializado antes de formar
  referências, e marcado válido após preencher o mapa. O construtor é local
  ao produtor: **`shared/src/boot_info.rs` congelado não foi alterado**.
- Preservam-se o stub de handoff, os limites de endereço, validações de
  `BootInfo`, mapa fail-closed e a retirada tardia da identidade já presentes
  na Wave 1. Não se alteram syscalls, tipos wire, direitos, IRQ ou DMA.

A memória reclamada no perfil testado é `0x1800000..0x8400000` (108 MiB).
É conservadora; não se promove um perfil mínimo de RAM não testado.

## Matriz executada, sem transformar falhas em passes

Rust `nightly-2026-09-02`; QEMU `1:8.2.2+ds-0ubuntu1.18`; OVMF
`2024.02-2ubuntu0.10`. Perfil de release, TCG/q35, 1 vCPU, 512 MiB,
`r02b-i1-logical-topology,pci-program,iommu-program-confirm`, init
`blk-conf-profile`, manifesto nativo, **sem assistant**, timeout 120 s.

| Gate | Resultado |
|---|---|
| Bootloader UEFI + kernel no perfil acima | Builds offline passaram, com warnings existentes |
| Helper de janela, testes diretos da produção | 4 passaram |
| Reservas PMM no harness Wave | 9 passaram, incluindo a nova exclusão de range realocado |
| Superfície ABI atual gerada vs manifest committed | Idêntica |
| `check-abi-freeze.sh` completo | **FAIL**: 5/132 transições históricas com deriva/proveniência não coberta; mesma classe já observada na baseline |
| Pin legado `deposit_claim_order_and_consumers` | **FAIL**: procura o antigo helper `claim_deposit_span`, removido pela alocação atómica |
| Testes diretos do pacote shared | **FAIL E0425** por `Vec` sem import em `assist_contract.rs:617`, ficheiro inalterado; compilação de shared arquivado do SHA baseline reproduziu o mesmo erro |
| Sessão nativa baseline, 512 MiB | **FAIL**: chegou ao scheduler, timeout 124, sem prompt; sidecar `marker_chains=BROKEN`, `exit_status=1` |
| Sessão nativa com patch, mesmo perfil | **FAIL**: janela inteira reclamada, PMM verificou 20 reservas antes/depois da importação, mas continuou sem prompt e com chains quebradas |

O runner devolveu processo 0 e imprimiu `[DONE]` nas sessões; isso **não**
sobrepõe o veredito de falha no sidecar. Não se marca RUN-01 resolvido.
Nenhuma mensagem `veridian> ` apareceu em qualquer um dos dois logs.
Uma campanha anterior da mesma baseline com 256 MiB também expirou antes

da shell; não se usa isso como prova de intermitência ou de causa única.

## Proveniência dos artefactos

A ESP baseline foi congelada antes da edição. O patch recompilou apenas
bootloader/kernel; os caminhos userland não mudaram. Os dois `init.elf` têm
SHA-256 `c5ed68d50c36aa7d7b795308a5fdca1a3e09617122bb933cee03dce4143b1235`,
e os `initramfs.tar` têm
`145cfad00b36de9e586d4c2e5c5426d640e25b5ad37505af099c01e564498ff5`.
A comparação não mistura clientes novos com contratos kernel diferentes.
Os dois boots reutilizaram essas ESPs com `--skip-build`, OVMF VARS separado
e disco de teste refeito pelo runner.

```sh
# Compilação do core alterado, no worktree Wave:
CARGO_BUILD_JOBS=2 cargo build --offline -p veridian-bootloader \
  --target x86_64-unknown-uefi --release
CARGO_BUILD_JOBS=2 cargo build --offline -p veridian-kernel \
  --target x86_64-unknown-none --release \
  --features r02b-i1-logical-topology,pci-program,iommu-program-confirm
# Converter kernel com llvm-objcopy; preservar os módulos inalterados da ESP.
bash tools/run-userland-tcg.sh --run-root "$run_root" --esp "$esp" \
  --skip-build --no-assistant --memory 512 --timeout 120
```

Logs completos comprimidos, hashes, excertos e sidecars:
[`evidence/2026-11-05-wave-window/`](evidence/2026-11-05-wave-window/).
O manifesto gerado foi comparado sem o regenerar, sem mudar amendments e
sem reduzir o replay de proveniência. Os testes históricos originais foram
mantidos: propostas de reorientação ampla de censos/expectativas **não** foram
publicadas para fazer a suite ficar verde. O draft ainda precisa dessa
reconciliação, conservando as propriedades de segurança cobertas.

## Fecho que falta

Não há prova de shell utilizável, spawn/VFS, recuperação de recursos, soak,
SMP, KVM ou hardware. O ownership físico demonstrado não eliminou o sintoma
pre-prompt na janela de 120 s. A continuação deve distinguir a paragem de
scheduler/timer da execução de serviços sem visibilidade e fechar os gates
legados/ABI sem enfraquecer a cobertura. `F-BH2-1/2/4/7` ficam corrigidos neste
ramo **por integrar/validar o conjunto**; RUN-01 permanece aberto.
