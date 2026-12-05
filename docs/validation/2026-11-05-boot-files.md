# BOOT-02 — comprimentos de ficheiros de firmware limitados

Data: 05/11/2026. Destino: `solo-integration`, em stack sobre o PR #902.
Base: `fcc3d244218dae76ab5ebf8cba8b2e4edda2426c`.
Correção: `5c940a1ec8a514a74d2e70f24797e4b60b1c506f`.
Ramo: `hoplite/lepreon-d295756e--boot-ownership--boot-files`.
Estado de `F-BH2-6`: corrigido e validado neste ramo, **por integrar**.

## Contrato e comparação

A baseline convertia `FileInfo.file_size()` com `as usize`, alocava um `Vec`
sem limite de comprimento e ignorava o número de bytes devolvido por `read`.
Na Wave 1 `c1c46da607a1bdfb5a3d015860be15412c201089`, os reads incompletos
já são rejeitados e os handles de filesystem são percorridos; os tamanhos
vindos de metadados continuam sem cap. O novo produtor adapta essa seleção
existente e reforça os limites, sem mudar o layout de `BootInfo`.

- Kernel e initrd: máximo de **64 MiB** cada; initramfs: **128 MiB**.
- Tamanho zero, conversão para `usize` impossível e excesso do limite são
  recusados **antes** da alocação do buffer.
- O bootloader usa `Vec::try_reserve_exact` e só depois inicializa o buffer;
  a falha de reserva devolve um erro explícito em vez de OOM deliberado.
- O helper de leitura aceita reads fragmentados, mas recusa EOF prematuro,
  erro de I/O ou contagem superior à slice pedida. Nunca publica um buffer
  incompleto como imagem válida.
- `shared` mantém-se `no_std` **sem dependência de allocator**: só contém a
  política de comprimentos e o helper de leitura. A alocação fica no UEFI.
- Um kernel inválido interrompe o boot. Initrd/initramfs inválidos são
  recusados com diagnóstico explícito, preservando o perfil sem módulos.

Estes caps cobrem os artefactos atuais (~6,6 MiB de kernel, ~4,7 MiB de init
ELF e ~15 MiB de initramfs). Não prometem que a soma dos máximos caiba em
qualquer perfil de RAM; falhas de alocação continuam a ser erros controlados.

## Gates executados

Toolchain `nightly-2026-09-02`, QEMU `1:8.2.2+ds-0ubuntu1.18`, OVMF
`2024.02-2ubuntu0.10`; backend **TCG**, não KVM ou hardware.

| Gate | Resultado |
|---|---|
| `veridian-shared`, host | 15 passaram, incluindo 6 testes de ficheiros |
| Miri, `-Zmiri-recursive-validation` | Os mesmos 15 passaram |
| Build UEFI debug | Passou |
| Build kernel debug predefinido, allocator-free | Passou |
| QEMU q35, 1 vCPU, 512 MiB, kernel válido e sem initrd | Arrancou até ao scheduler |
| Mesmo perfil, kernel vazio | `Kernel file rejected: InvalidSize(Empty)` |
| Mesmo perfil, kernel com 67 108 865 bytes | Recusa de `TooLarge`, máximo 67 108 864 bytes, antes de reclamar/copiar a imagem |

Os boots usaram os artefactos do commit da correção acima. Logs e metadados:
[`evidence/2026-11-05-boot-files/`](evidence/2026-11-05-boot-files/).
Cada QEMU foi encerrado por `timeout --foreground 20s` com exit 124: no caso
válido, idle sem initrd; nos negativos, panic de recusa esperado. Não é
prova de shell, userland funcional ou recuperação de recursos em execução.

Comandos de build e host, a partir do checkout:

```sh
repo="$(pwd)"
cargo build -p veridian-bootloader --target x86_64-unknown-uefi
cargo build -p veridian-kernel --target x86_64-unknown-none
(cd /tmp && cargo test --manifest-path "$repo/Cargo.toml" \
  -p veridian-shared --target x86_64-unknown-linux-gnu)
(cd /tmp && MIRIFLAGS=-Zmiri-recursive-validation cargo miri test \
  --manifest-path "$repo/Cargo.toml" -p veridian-shared \
  --target x86_64-unknown-linux-gnu)
```

Para reproduzir os casos QEMU, usar o comando e a ESP descritos no
[registo de ownership](2026-11-05-kernel-window.md), com 512 MiB. Converter
este kernel com `llvm-objcopy -O binary`, e preparar três ESPs independentes:
ficheiro normal; ficheiro truncado a zero bytes; cópia do ficheiro normal
estendida para `64 * 1024 * 1024 + 1` bytes. Usar cópias limpas de OVMF VARS.
O caso oversized foi criado como ficheiro esparso; o limite é verificado nos
metadados, sem precisar de ler os bytes adicionais.

A regressão de reads fragmentados/truncados executa o helper de produção
com um leitor host controlado. Não foi simulado firmware que anuncie um
comprimento mas devolva outro; a contagem impossível é testada no host/Miri.
A falha real de alocação no firmware e a conversão `usize` em target de 32
bits não foram exercitadas. Os avisos preexistentes de build mantêm-se.

Os bloqueios de userland/multiprocess observados no smoke TCG continuam
separados desta correção; `F-BH2-5`, permissões/aliases de boot, RUN-01,
SMP/hardware e release não ficam fechados por estes gates.
