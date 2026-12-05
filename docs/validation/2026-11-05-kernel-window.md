# SEC-01 / BOOT-02 — ownership da janela física do kernel

Data: 05/11/2026. Destino: `solo-integration`, em stack sobre o PR #901.
Base: `90a790f00e041b67fdde6dd9a315b283eb36e382`.
Correção: `18ac67d29c4bec6516d277ed50dc4d09ff66c1d5`.
Estado: corrigido e validado no ramo `hoplite/lepreon-d295756e--boot-ownership`,
**por integrar**. Não fecha globalmente SEC-01, BOOT-02 ou RUN-01.

## Problema e conciliação

`F-BH2-1` também se aplica ao produtor desta baseline: copiava a imagem para
2 MiB sem reclamar a memória, mapeava bytes adicionais e só o PMM reservava
a extensão calculada pelo linker. O firmware podia entregar páginas dessa
janela a outras alocações antes de o kernel iniciar. A linha Native Alpha
ampliava o slack BSS de 64 para 96 MiB, mas não reclamava a extensão. A Wave 1
reclamava somente as páginas do ficheiro, deixando a cauda mapeada sem
ownership; conservava também `F-BH2-2` (reserva fixa em 2 MiB) e `F-BH2-4`
(páginas retidas por candidatos parcialmente reclamados).

Foram comparadas as referências `be9d07cb693ccc5a4baa11d00f6313b115d3d305`
(Native Alpha) e `c1c46da607a1bdfb5a3d015860be15412c201089` (Wave 1).
A solução reutiliza a estratégia Wave de preferir 2 MiB e realocar para
memória convencional alinhada, mas faz **uma alocação contígua completa por
candidato**, em vez de reclamar páginas individualmente. A API de firmware
`AllocatePages(AllocateAddress, ...)` reclama as páginas contíguas no endereço
pedido; uma recusa não deixa uma lista de reclamações parciais do produtor.
Contrato consultado: [EDK II stable202402, EFI_ALLOCATE_PAGES](https://github.com/tianocore/edk2/blob/edk2-stable202402/MdePkg/Include/Uefi/UefiSpec.h).

## Invariantes da alteração

- Um único `KernelWindow` calcula a reserva, os 4 KiB a reclamar e os 2 MiB a
  mapear, com adições verificadas e limite de uma page directory (1 GiB).
- A base tem de ser alinhada a 2 MiB e a janela termina até 4 GiB, dentro da
  identidade inicial. Candidatos não atravessam descritores convencionais.
- O budget de BSS é 96 MiB, com guarda de alinhamento; o linker recusa uma
  BSS maior. O PMM confirma também que a extensão ligada cabe na janela.
- A janela inteira é reclamada e registada antes da cópia. O PMM reserva-a
  usando `BootInfo.kernel_phys_start`, nunca uma base física fixa.
- `BootInfo.kernel_size` mantém o comprimento do ficheiro; nenhum campo ou
  layout do handoff muda. O produtor passa a recusar overflow da stash de
  reservas, como já fazia a Wave 1.
- A reserva é deliberadamente conservadora: este debug usa uma janela de
  **106 MiB**, incluindo slack não alocável. Não se certifica um perfil de
  RAM inferior ao efetivamente testado.

A revisão independente não encontrou defeitos na alteração. As permissões
W+X/aliases iniciais de `F-BH2-3` / `A-BOOT-1-3` não são alteradas nem
consideradas resolvidas.

## Gates e resultados

Toolchain: `nightly-2026-09-02`. QEMU `1:8.2.2+ds-0ubuntu1.18`, OVMF
`2024.02-2ubuntu0.10`, instalados após autorização explícita, do Ubuntu Noble.
O setup idempotente fica em `.hoplite/setup.sh`; foi executado pelo mecanismo
`setup` da sandbox com exit 0 e versões já correspondentes.

| Gate | Resultado |
|---|---|
| `veridian-shared`, host | 9 passaram, incluindo 4 novos testes de janela |
| `veridian-shared`, Miri com validação recursiva | 9 passaram |
| `r01a-host`, sem features adicionais | 945 passaram; 19 ignorados; doctests: 19 passaram, 1 ignorado |
| Bootloader UEFI debug e release | Passaram |
| Kernel debug predefinido | Passou, incluindo o ASSERT de BSS |
| QEMU/TCG, q35, 1 vCPU, 256 MiB, sem initrd | Realocou para `0x1800000..0x8200000`; PMM verificou 15 reservas; chegou ao scheduler |
| Mesmo perfil, 512 MiB | Mesmos marcadores de ownership, PMM e scheduler |
| Mesmo perfil, 64 MiB, negativo | Recusou sem copiar: `No contiguous firmware-owned kernel window available` |

Os três boots foram repetidos com os artefactos da correção `18ac67d29`.
Os logs, metadados e hashes estão em
[`evidence/2026-11-05-kernel-window/`](evidence/2026-11-05-kernel-window/).
Nos perfis sem initrd, `timeout` de 20 s terminou com 124; os marcadores de
scheduler mostram o estado idle alcançado, **não** uma shell utilizável.
No negativo de 64 MiB, 124 encerrou o panic de firmware esperado; não é um
boot aprovado nem uma prova de recuperação de esgotamento em userland.

Comandos host (lançar fora da árvore para evitar herdar `build-std`):

```sh
repo="$(pwd)"
(cd /tmp && cargo test --manifest-path "$repo/Cargo.toml" \
  -p veridian-shared --target x86_64-unknown-linux-gnu)
(cd /tmp && MIRIFLAGS=-Zmiri-recursive-validation cargo miri test \
  --manifest-path "$repo/Cargo.toml" -p veridian-shared \
  --target x86_64-unknown-linux-gnu)
(cd /tmp && RUST_MIN_STACK=16777216 cargo test \
  --manifest-path "$repo/kernel/tests/r01a-host/Cargo.toml" -- --test-threads=1)
cargo build -p veridian-bootloader --target x86_64-unknown-uefi
cargo build -p veridian-bootloader --target x86_64-unknown-uefi --release
cargo build -p veridian-kernel --target x86_64-unknown-none
```

O kernel foi convertido com o `llvm-objcopy -O binary` do toolchain fixado.
Para cada tamanho de RAM, usar uma cópia limpa de `OVMF_VARS_4M.fd` e a ESP
contendo apenas `EFI/BOOT/BOOTX64.EFI` e `EFI/veridian/kernel.bin`:

```sh
timeout --foreground 20s qemu-system-x86_64 \
  -machine q35,accel=tcg -cpu max -m 256M -smp 1 \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,file="$vars" \
  -drive format=raw,file=fat:rw:"$esp" \
  -display none -serial file:"$log" -monitor none -no-reboot
```

## Limitações e próximas pendências

Esta campanha é emulada, BSP-only; não demonstra KVM, SMP ativo, IRQ/DMA,
hardware real, release nem estabilidade prolongada. A campanha de userland
é uma frente distinta: a primeira tentativa TCG com init multiprocess e
512 MiB não chegou ao marcador KV e emitiu falhas de alocação de Untyped.
Também revelou que o runner podia exceder o timeout com saída serial
contínua; a correção do runner e a investigação do loader são necessárias
antes de promover esse gate. Não se atribui essa falha automaticamente à
janela de boot, nem se declara resolvida por reduzir a cobertura.
