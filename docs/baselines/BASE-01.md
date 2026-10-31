# BASE-01 — Base verificavel de kernel e componentes

Destino: `solo-integration`, partida `cb528d97a1648ce30521f2f763d418d82de4fc8b`.
Execucao: `feat/base-01-verified-baseline`. Trabalho iniciado em 31/10/2026,
seguindo a prioridade BASE-01 do AGENTS.md. A integracao das outras linhas e
os bloqueios RUN-01/SEC-01 continuam pendentes; este recorte nao certifica uma
alpha com shell, persistencia ou IA.

O recorte verifica a base atual antes de transportar novas funcionalidades:
suite host integral sem filtros, parser/consumer de componentes, verificadores
de logs, seis builds release e tres ciclos TCG do processo selado A3.
O comando exige checkout limpo, conserva falhas/timeouts e regista SHA das
fontes, comandos, ambiente relevante, binarios, firmware e logs. Cada perfil
conserva o seu ELF antes de compilar o seguinte. Os testes host correm fora
da configuracao freestanding do workspace, com opt-level=1, overflow checks e
debug assertions explicitamente ativos. A primeira passagem sem otimizacao
tambem ficou conservada.

## Comparacao antes de integrar

| Linha | SHA | Diferencas exclusivas face a solo |
|---|---|---|
| solo-integration | cb528d97a1648ce30521f2f763d418d82de4fc8b | sete commits depois da base comum e34950b1 |
| integration/native-alpha | be9d07cb693ccc5a4baa11d00f6313b115d3d305 | 766 commits; solo tem sete que esta linha nao contem |
| wave1-integration | c1c46da607a1bdfb5a3d015860be15412c201089 | 5092 commits; solo tem sete que esta linha nao contem |

Native Alpha e Wave 1 partilham a base `c9f32835911058f4677bc50d31472c5c5bdc14d0`,
com 637/4963 commits exclusivos. Contagens de commits nao medem equivalencia
funcional. A evidencia regista tambem os objectos Git dos ficheiros comparados.

Os dois ficheiros de ABI de syscalls diferem entre as tres linhas. `lifetime.rs`
e `aud055_tests.rs` existem em solo e nao nesses caminhos nas outras duas;
isto localiza a correcao AUD-055 e os seus testes, sem provar a ausencia de
mecanismos equivalentes. O freeze Wave 1 e os seus pacotes shell/pm nao estao
em solo; `ci-boot-smoke.ps1` esta em Native Alpha. O manifesto do VFS core e
byte-identico nas tres. Nao transportar uma fila de features ou numeros de ABI
sem conciliar estes contratos.

## Comando reproduzivel

Python >=3.11, bash, Git, Rust/nightly do rust-toolchain.toml, llvm-tools-preview,
QEMU x86_64 e OVMF. Fazer fetch das tres linhas para que os SHAs fixados sejam
resolvidos; manter as credenciais/proxy do ambiente. Exemplo neste executor:

```bash
. "$HOME/.cargo/env"
LD_LIBRARY_PATH=/workspace/scratch/u41-qemu/usr/lib/x86_64-linux-gnu \
python3 -B tools/check-integration-baseline.py \
  --output /workspace/scratch/base01-campaign \
  --target-dir /workspace/scratch/base01-target \
  --qemu /workspace/scratch/u41-qemu/usr/bin/qemu-system-x86_64 \
  --qemu-data-dir /workspace/scratch/u41-qemu/roms \
  --ovmf-code /workspace/scratch/u41-qemu/usr/share/OVMF/OVMF_CODE_4M.fd \
  --ovmf-vars /workspace/scratch/u41-qemu/usr/share/OVMF/OVMF_VARS_4M.fd
```

Usar outro diretorio de output para uma nova campanha: nao sobrescrever a falha
anterior. O timeout de boot e 90 segundos por ciclo; o processo QEMU termina
somente depois de observar a cadeia de marcadores e mais dois segundos sem
fault. Exit -15 nesse caso e paragem controlada do runner, nao saida do OS.
Tres arranques sao uma verificacao curta de repeticao, nao um soak prolongado.

Perfis de kernel: default; component-manifest,bringup-self-tests; storage-d1;
r01c2-smp-migration; r02b-i3ar2-linearizable; r01d-tlb-ack. Todos sao builds
release, mas apenas o perfil de componentes executa nesta campanha TCG smp1.
O kernel, bootloader e init sao compilados nesta fonte. O payload A3 e o ELF
selado em kernel/payloads/roottask_exit, comparado com o hash aceite pelo kernel;
nao e uma recompilacao nem uma demonstracao da shell. A imagem contem init,
mas o perfil manifest executa o componente A3. KVM, SMP real, rede, VFS E2E,
LLM/OCR e os tres bloqueios Wave 1 exigem campanhas separadas.

Resultados e disposicoes serao associados a esta campanha depois da execucao.

O primeiro comando completo parou no verificador I.LC: cinco fixtures positivas
falharam porque o script 100644 era executado diretamente. Dez negativas
contavam esse erro de arranque como recusa. A correcao chama Bash explicitamente
e exige exit 1 com diagnostico do proprio verificador; as 15 fixtures passaram.
O teste Python inclui a recusa de um exit 126, alem de frames perdidos,
marcadores truncados/fora de ordem/concatenados, citacoes e faults tardios.
O diretorio original da campanha foi conservado e a campanha corrigida usa
`/workspace/scratch/base01-campaign-corrected`.

A segunda campanha passou os gates host/build mas QEMU terminou antes do boot
com `Block node is read-only`: faltava readonly=on no frontend do disco FAT.
Corrigiu-se exclusivamente o argumento de arranque do runner, mantendo o backend
fat:ro. As duas tentativas ficam conservadas. A campanha completa final usa
`/workspace/scratch/base01-campaign-final`; a identidade da imagem sera comparada
com a tentativa anterior ao boot.

O frontend IDE de QEMU 6.2 continuou a recusar fat:ro, mesmo com readonly=on.
Uma sondagem com CPU pausado confirmou que o frontend VirtIO aceita essa
combinacao. A execucao final usa `if=virtio,readonly=on,file=fat:ro:...` para o
ESP; isto muda o transporte de boot usado pelo firmware e nao certifica o
driver VirtIO nativo. A imagem continua byte-identica e somente de leitura.

`--image-from` permite repetir apenas o arranque depois de uma falha anterior
a qualquer execucao do guest. Exige todos os gates host/build aprovados,
mesmos inputs (exceto o runner), mesmas definicoes AST de gates/verificador/
packaging, checksums dos logs, dos seis ELF e da imagem. A dependencia conserva
o SHA e o recibo originais; o novo arranque conserva o seu proprio SHA.
Alteracoes de fontes, gates ou imagens recusam esse reaproveitamento.
