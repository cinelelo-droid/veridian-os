# BASE-01 — Base verificavel de kernel e componentes

Destino: `solo-integration`, partida `cb528d97a1648ce30521f2f763d418d82de4fc8b`.
Frente: `feat/base-01-verified-baseline`, iniciada em 31/10/2026 segundo o
AGENTS.md. O recorte de kernel/componentes passou os gates abaixo. A integracao
das outras linhas e os bloqueios RUN-01/SEC-01 continuam abertos. Este resultado
nao certifica uma alpha com shell, persistencia ou IA.

## Resultado e procedencia

Os gates host/build passaram em `32b10a08c39c05ec67872691cc7a350ad4d20752`;
os tres arranques TCG passaram em `f22b04ee57af3a2e283a171a5c8915b9829edaec`,
com exatamente a imagem desses gates. As fontes de kernel, runtime e testes de
componentes sao byte-identicas entre os commits; so mudou o runner. Antes da
reutilizacao foram comparados os inputs, logs, ELF, imagem e as definicoes AST
dos gates, do verificador e do packaging. Cada recibo conserva o seu SHA real.

| Gate | Resultado |
|---|---|
| Host r01a, biblioteca | 944 passaram; 19 ignorados |
| Host r01a, documentacao | 19 passaram; um exemplo ignorado |
| Componentes, biblioteca/integracao | 271 / 453 passaram; zero falhas |
| Verificadores de logs, fixtures sinteticas | I.LC 15/15; I.3A-F 14/14; I.3A-R2 16/16 |
| Verificador BASE-01 | oito casos passaram, incluindo recusas |
| Builds release de kernel | seis perfis passaram; ELF individual conservado |
| Bootloader / init | ambos compilados |
| Processo A3 em QEMU 6.2, TCG smp1 | 3/3 ciclos; A1/A2 conservam 31061 frames; A3 restaura PMM/registos |
| Lifetime em cada ciclo | switches=1, stale_events=0, stale_completions=0 |
| Reutilizacao com hashes de fonte/imagem divergentes | duas recusas antes de executar o guest |

Os 19 testes unitarios ignorados nao foram executados: 18 auditorias C-12
substituidas pelos controlos C-13 e uma baseline negativa que provoca panic
intencional. O exemplo de documentacao ignorado tambem fica fora da cobertura.
Os testes host correram fora da configuracao freestanding, com opt-level=1,
overflow checks e debug assertions explicitamente ativos. A passagem inicial
sem otimizacao tambem foi conservada. Nao se alteraram kernel, ABI ou grants.

O [manifesto](../../kernel/logs/solo-integration/base01/manifest.json) conserva
85 artefactos e fixa 1472 fontes. Inclui os gates, os seis ELF, a imagem,
os tres logs nativos, falhas anteriores ao boot, recusas, comparacao de ABI
e patch do tooling. O coletor revalida os checksums, a fonte dos commits e os
marcadores/conservacao, sem editar os logs originais.

## Comparacao antes de integrar

| Linha | SHA | Commits exclusivos face a solo |
|---|---|---|
| solo-integration | cb528d97a1648ce30521f2f763d418d82de4fc8b | sete depois da base comum e34950b1 |
| integration/native-alpha | be9d07cb693ccc5a4baa11d00f6313b115d3d305 | 766; solo tem sete que esta linha nao contem |
| wave1-integration | c1c46da607a1bdfb5a3d015860be15412c201089 | 5092; solo tem sete que esta linha nao contem |

Native Alpha e Wave 1 partilham `c9f32835911058f4677bc50d31472c5c5bdc14d0`,
com 637/4963 commits exclusivos. Contagens nao demonstram equivalencia funcional.
O recibo conserva as bases comuns e os objectos Git dos ficheiros comparados.

Os dois ficheiros de ABI de syscalls diferem entre as tres linhas.
`lifetime.rs` e `aud055_tests.rs` existem em solo e nao nesses caminhos nas
outras duas; isto localiza a correcao AUD-055 e os testes, sem provar ausencia
de mecanismos equivalentes. O freeze Wave 1 e os seus pacotes shell/pm nao
estao em solo; `ci-boot-smoke.ps1` esta em Native Alpha. O manifesto do VFS core
e byte-identico nas tres linhas, o que nao certifica a igualdade do seu codigo.

### Conciliacao de ABI pendente

| Numero | Native Alpha | Wave 1 |
|---:|---|---|
| 70 | SYS_VSPACE_DESTROY | SYS_DEVICE_CLAIM |
| 71 | SYS_TCB_STATE | SYS_VCPU_REGS |
| 72 | SYS_KLOG_READ | SYS_VCPU_SREGS |
| 73 | SYS_STALLWATCH | SYS_GMEM_MAP_RANGE |
| 74 | SYS_GET_RANDOM | SYS_GMEM_MAP_IOMEM |
| 75 | SYS_UNTYPED_RESET | SYS_DEVICE_CFG |
| 76 | SYS_VIRTIO_READ_CFG | SYS_VCPU_KICK |
| 77 | SYS_GUEST_RUN | SYS_INTERRUPT_MSI_BIND |

A [comparacao verificavel](../../kernel/logs/solo-integration/base01/initial/abi-comparison.json)
conserva os ficheiros por SHA e as constantes publicas decimais. Exclui nomes
SYS_ERR e placeholders RESERVED dos conflitos. Igualdade numerica de outros
nomes nao certifica formatos, registos, direitos ou semantica. Conciliar exige
escolher o contrato, adaptar consumidores e validar a combinacao; nenhum numero
ou dispatcher foi alterado nesta frente.

## Reproduzir e verificar

Requisitos: Python >=3.11, bash, Git, nightly fixado em rust-toolchain.toml,
llvm-tools-preview, QEMU x86_64 e OVMF. Fazer fetch das tres linhas para resolver
os SHAs. Exemplo neste executor, com um diretorio de output ainda inexistente:

```bash
. "$HOME/.cargo/env"
LD_LIBRARY_PATH=/workspace/scratch/u41-qemu/usr/lib/x86_64-linux-gnu \
python3 -B tools/check-integration-baseline.py \
  --output /workspace/scratch/base01-reproduce \
  --target-dir /workspace/scratch/base01-target \
  --qemu /workspace/scratch/u41-qemu/usr/bin/qemu-system-x86_64 \
  --qemu-data-dir /workspace/scratch/u41-qemu/roms \
  --ovmf-code /workspace/scratch/u41-qemu/usr/share/OVMF/OVMF_CODE_4M.fd \
  --ovmf-vars /workspace/scratch/u41-qemu/usr/share/OVMF/OVMF_VARS_4M.fd
```

O comando exige checkout limpo, conserva falhas/timeouts e regista fontes,
comandos, ambiente relevante, binarios, firmware e logs. Cada perfil conserva
o seu ELF antes do seguinte. Os perfis sao default; component-manifest,
bringup-self-tests; storage-d1; r01c2-smp-migration; r02b-i3ar2-linearizable;
r01d-tlb-ack. Apenas componentes executa nesta campanha TCG smp1.

O kernel, bootloader e init sao compilados; o payload A3 e o ELF selado em
kernel/payloads/roottask_exit, comparado com o hash aceite pelo kernel. A imagem
contem init, mas o perfil manifest executa o componente A3. O firmware le o ESP
por VirtIO somente de leitura; isso nao certifica o driver VirtIO nativo.
KVM, SMP real, rede, VFS E2E, LLM/OCR e os bloqueios Wave 1 exigem outras campanhas.

O timeout e 90 segundos por ciclo. QEMU termina depois dos marcadores e mais
dois segundos sem fault; exit 0 neste executor e a paragem controlada do runner,
nao uma saida do OS. Tres arranques sao repeticao curta, nao soak prolongado.

`--image-from DIR` repete apenas o arranque apos uma falha anterior a qualquer
execucao do guest. Exige os gates host/build aprovados, fontes iguais exceto o
runner, mesmas definicoes AST de gates/verificador/packaging e checksums dos
logs, seis ELF e imagem. A dependencia conserva o SHA e recibo originais.
Alteracoes de fonte, gates ou imagem recusam esse reaproveitamento.

Depois de conservar os artefactos e fazer commit:
`python3 -B kernel/logs/solo-integration/base01/verify.py` num checkout limpo.
O verificador reconta checksums, fontes e marcadores ja executados. O recibo
fica em `/workspace/scratch/base01-delivery-receipt.json`.

## Disposicao das falhas de tooling

A primeira campanha falhou cinco fixtures positivas I.LC: um script 100644 era
executado diretamente. Dez negativas contavam esse erro como recusa. A correcao
invoca Bash e exige exit 1 com diagnostico do verificador; as 15 passaram.
O novo verificador cobre tambem lancamento recusado com exit 126, perda de
frames, marcadores truncados/fora de ordem/concatenados, citacoes e faults tardios.

As duas tentativas IDE de FAT somente de leitura terminaram antes do guest com
`Block node is read-only`, inclusive com readonly=on no frontend. Uma sondagem
com CPU pausado confirmou a aceitacao do frontend VirtIO; a campanha final
passou com `if=virtio,readonly=on,file=fat:ro:...`. As tentativas e a imagem
byte-identica foram conservadas. As sondagens pausadas nao contam como boot.

BASE-01 fica verificavel neste branch. A integracao em solo, o transporte das
outras linhas e RUN-01/SEC-01 continuam abertos. O trabalho U85 anterior ficou
preservado e publicado em `feat/u85-file-discovery`, SHA
`b9b0eb1decea10b5068cbd1dfb8df96d73c93444`.
