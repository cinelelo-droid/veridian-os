# SEC-01 — Revogação IOPB observada em Ring 3

Frente `test/sec01-ring3-ioport-revocation`, baseada em
`3ef376e4e010969a73e076f1b4ed5325d80b204f`, com destino a `solo-integration`.
Fonte testada: `df5b86e5ce9e48979e2dad2678f0127262ffe4c6`.
**Estado: por integrar; F-GC-2 continua aberto para SMP.**

A correção local anterior atualiza o bitmap IOPB da CPU atual ao terminar a
revogação. A evidência anterior inspecionava a TSS ativa; faltava observar o
efeito numa instrução de I/O executada por uma thread em Ring 3. Esta frente
acrescenta essa prova e o percurso de recuperação através da ABI existente.
Não altera kernel, syscalls, layout de TSS ou allowlist de componentes.

## Percurso observado

O feature opt-in `init/sec01-ioport-ring3` substitui a sequência normal de init
apenas na imagem de teste. Um controlador estaciona a segunda thread de boot,
cria um worker com CSpace própria e entrega-lhe apenas uma capacidade IoPort
para `0x80`. O controlador conserva a autoridade SystemManager. As threads
partilham a VSpace para recolher observações; não se demonstra isolamento de
memória entre estes dois participantes cooperantes.

O worker usa `SYS_IOPORT_ENABLE`, confirma CPL 3 e executa um IN permitido.
Revoga a sua própria capacidade e executa outro IN. O handler de #GP de
produção envia fault IPC e bloqueia a thread. O controlador compara IPC com
`FaultSnapshotAbi`: vetor 13, erro/endereço zero, RIP exatamente no símbolo
`sec01_denied_in`, IOPL e VM desativados. O verificador host confere esse RIP
com o ELF realmente construído e exige CS de Ring 3 no log do kernel.

O contador read-only de context switches é amostrado antes de revoke, carregado
em RAX imediatamente antes do IN e lido pelo controlador ao receber o fault.
Exige-se `before == at_fault` e `receiver == before + 1`, sem overflow. Assim,
uma troca de thread que reconstruísse a IOPB e escondesse o defeito anterior
faz o teste falhar, incluindo uma troca depois da última carga do contador.
Não há yield nem impressão na janela de revoke até ao IN esperado.

O controlador volta a conceder a porta, faz restart-at pela syscall normal de
fault reply e observa outro IN concluído. O worker suspende-se; o controlador
elimina o TCB e revoga os grants criados pelo teste. Não se afirma conservação
completa de PMM/objetos deste perfil; a conservação A3 pertence à campanha
normal separada. O teste apenas lê a porta `0x80`, sem OUT ou escritas a dispositivos.

## Controlo histórico e resultados

O controlo histórico parte da mesma fonte, num worktree e target privados.
Substitui exclusivamente o corpo de `recompute_ioport_ranges` pela versão de
`a88f6200cb8706f51e341ceac18011fd5c1ce463`, anterior ao refresh local.
O mesmo init, firmware, ABI e perfil QEMU são usados. A aprovação desse controlo
exige a observação específica `denied IN returned after revoke`: um timeout,
falha de lançamento ou outro fault não conta como reprodução. O patch, a fonte
do módulo e o ELF deste controlo ficam conservados; a verificação da entrega
não depende da permanência do seu commit detached ou do cache Cargo.

| Gate | Resultado |
|---|---|
| Oráculo Rust usado por init | 9 testes novos passaram, incluindo fault incorreto, flags privilegiadas, switches e overflow |
| Verificador de logs Ring 3 | 8 testes passaram, incluindo RIP/CS/erro errados, truncamento, duplicados e falha tardia |
| Runner genérico | 27 testes e prova real de dois worktrees passaram |
| Host do OS | 990 passaram; os 19 ignorados anteriores conservam os mesmos nomes |
| Documentação host | 19 passaram; um exemplo ignorado mantido |
| Componentes | 271 testes de biblioteca e 453 de integração passaram |
| Verificadores existentes | I.LC 15; I.3A-F 14; R2 16 passaram |
| Builds normais | seis perfis de kernel, bootloader UEFI e init passaram |
| TCG normal | três arranques A3 passaram, incluindo ownership e bitmap local |
| TCG Ring 3 | três ciclos IN permitido → revoke → #GP exato → regrant/recuperação → limpeza passaram |
| TCG histórico | IN regressou após revoke; defeito anterior reproduzido |

Todos os ensaios nativos usam TCG, q35, qemu64+NX, 256 MiB e uma CPU. Cada
ciclo começa com uma cópia nova de OVMF VARS e observa mais dois segundos após
os marcadores esperados. Os seis ELFs de kernel normais são idênticos aos da
entrega VAL-01 anterior. O init de teste e o kernel histórico são reconstruídos
em targets exclusivos, com eventos Cargo `fresh=false`, snapshots e hashes.

O primeiro runner dedicado falhou antes de lançar QEMU: tentou usar o retorno
de `verify_image`, que apenas valida, como mapa de snapshots. A chamada foi
corrigida para obter esse mapa de `verify_builds`. O recibo FAIL, log original,
build de init e primeira campanha normal aprovada ficam conservados em
`tooling-failure` e `initial-normal`. A campanha completa foi repetida depois
da correção do runner; a única diferença de fonte entre essas duas execuções
normais é esse script.

O primeiro ensaio de desenvolvimento usou fontes ainda não commitadas e o
kernel default da entrega anterior. Fica arquivado como **development-preflight**,
separado dos três ciclos finais ligados à fonte congelada. Os nove testes
direcionados e a pesquisa do trabalho já existente também ficam conservados.

## Reproduzir e verificar

Criar primeiro uma campanha normal num checkout limpo:

```bash
. "$HOME/.cargo/env"
LD_LIBRARY_PATH=/workspace/scratch/u41-qemu/usr/lib/x86_64-linux-gnu \
python3 -B tools/check-integration-baseline.py \
  --output /workspace/scratch/sec01-ring3-ioport/reproduce-normal \
  --target-dir /workspace/scratch/sec01-ring3-targets \
  --qemu /workspace/scratch/u41-qemu/usr/bin/qemu-system-x86_64 \
  --qemu-data-dir /workspace/scratch/u41-qemu/roms \
  --ovmf-code /workspace/scratch/u41-qemu/usr/share/OVMF/OVMF_CODE_4M.fd \
  --ovmf-vars /workspace/scratch/u41-qemu/usr/share/OVMF/OVMF_VARS_4M.fd

LD_LIBRARY_PATH=/workspace/scratch/u41-qemu/usr/lib/x86_64-linux-gnu \
python3 -B tools/run-ioport-ring3.py \
  --campaign /workspace/scratch/sec01-ring3-ioport/reproduce-normal \
  --output /workspace/scratch/sec01-ring3-ioport/reproduce-native \
  --target-dir /workspace/scratch/sec01-ring3-targets --runs 3 --with-before
```

Os caminhos de QEMU/OVMF acima descrevem este ambiente. Usar os equivalentes
instalados noutro host. `--target-dir` é o pai de targets privados novos, não
um cache partilhado entre checkouts. O init deste teste usa o kernel **default**
e o loader legado; não substituir o fixture selado de component-manifest.

O [manifesto](../../kernel/logs/solo-integration/sec01-ring3-ioport/manifest.json)
fixa recibos, fontes, builds, imagens, logs e resultados. Para reverificar a
entrega arquivada, sem recompilar nem aceder aos targets vivos:

```bash
python3 -B kernel/logs/solo-integration/sec01-ring3-ioport/evidence.py
```

O recibo dessa verificação fica em
`/workspace/scratch/sec01-ring3-ioport/delivery-receipt.json`.

## Pendências e limites

Esta prova fecha a lacuna local de execução IN em Ring 3, não o protocolo de
revogação concorrente em SMP. Continuam pendentes a linearização de grant,
revoke e dispatch, o desarme de vítimas ativas noutras CPUs com confirmação e
o lifetime de TCB/CSpace durante o sweep. Não se demonstram multi-AP, KVM,
hardware, IRQ/DMA, shell ou VFS E2E, nem a disposição do achado noutras linhas.
Os testes e a correção local ainda têm de ser integrados na baseline de destino.

A proveniência cobre os inputs declarados, com Cargo, compilador e ferramentas
confiados; não constitui um build hermético ou atestado criptográfico.
