# SEC-01 — Inicializacao tipada de BootInfo (F-BH2-7)

A correcao esta validada em `fix/sec01-bootinfo-initialization`, commit
`ec7b858d8cda73f327f56afada80c4c19be53476`, a partir de
`6e4619a86df030f595506ae7a240e898e5806dd9`. Destino: solo-integration.
A integracao em solo e a adaptacao das outras linhas permanecem pendentes.
A disposicao do ledger Wave 1 conserva o seu proprio ambito e estado.

## Problema e correcao

O bootloader formava `&mut BootInfo` sobre paginas LOADER_DATA sem inicializar
o objeto. MemoryRegionKind, PixelFormat e Option exigem tags validas; o produtor
nao pode depender dos bytes deixados pelo firmware. O padrao foi confirmado nas
tres linhas principais. A pesquisa inicial percorreu 1657 referencias locais
de remotos/arquivo e nove conteudos distintos de bootloader; apos novo fetch,
1661 referencias conservaram os mesmos nove conteudos. Essa pesquisa identifica
texto e nao certifica equivalencia funcional nem a inexistencia de outra solucao.

[BootInfo::empty](../../shared/src/boot_info.rs) constroi um estado Rust
inicializado, sem recursos ativos. A magic zero recusa is_valid ate o produtor
preencher a entrega. initialize_in recebe MaybeUninit e escreve esse valor antes
de devolver a referencia tipada. O bootloader cria inicialmente apenas uma
referencia a MaybeUninit, sobre paginas exclusivas, alinhadas e suficientes.
A publicacao de MAGIC e os dados reais de reservas/recursos mantem o percurso.

A inicializacao refere-se a valores Rust. Nao promete zerar padding nem os
payloads inativos de Option para serializacao. Nao altera a confianca do kernel
em outros metadados de boot nem resolve F-BH2-1 ou os restantes achados do handoff.

## Validacao

| Controlo | Resultado |
|---|---|
| Regressao anterior | um teste estrutural falhou na fonte antiga; nenhuma referencia invalida foi executada |
| Testes dirigidos | seis passaram; definicao real de shared, sem o facade PMM |
| Memoria suja | padroes 0, 0x55, 0xaa, 0xff; endereco preservado e canarios intactos |
| Estado inicial | recursos ausentes, entradas Reserved, magic invalida ate configuracao |
| Reinicializacao / reservas | estado antigo eliminado; 24 slots livres e overflow recusado sem alterar a tabela |
| Layout x86_64 | 6712 bytes, alinhamento 8 e quinze offsets iguais antes/depois |
| Declaracoes do handoff | campos, repr e discriminantes identicos |
| Host r01a | 950 passaram; 19 ignorados mantidos |
| Documentacao host | 19 passaram; um exemplo ignorado mantido |
| Componentes | 271 de biblioteca e 453 de integracao passaram |
| Verificadores sinteticos | BASE-01 oito casos; I.LC 15/15; I.3A-F 14/14; R2 16/16 |
| Builds release | seis perfis de kernel, bootloader e init passaram |
| TCG smp1 A3 | 3/3; A1/A2 conservam 31061 frames, A3 restaura PMM/registos |
| Lifetime por ciclo | switches=1; stale_events=0; stale_completions=0 |
| Imagem face a BASE-01 | so EFI/BOOT/BOOTX64.EFI difere; kernel.bin, init.elf e tar identicos |

Os 19 testes unitarios ignorados sao os mesmos da BASE-01: 18 auditorias C-12
substituidas pelos controlos C-13 e uma baseline de panic intencional. Nao foram
executados nem convertidos em sucessos. O exemplo de documentacao ignorado
tambem permanece fora da cobertura. Os testes host usaram opt-level=1, overflow
checks e debug assertions ativos. Rustfmt localizado passou em shared/boot_info
e no novo ficheiro de testes; nao se reformataram os ficheiros grandes herdados.

## Comandos e evidencia

A campanha foi completa, sem --image-from: bootloader/shared mudaram, pelo que
os gates e a imagem antigos nao eram reutilizaveis. Foi executada num checkout
limpo do commit acima, com 1473 fontes fixadas, QEMU 6.2 TCG, qemu64,+nx, q35,
256 MiB, smp1 e OVMF 4M. O perfil nativo e component-manifest,bringup-self-tests;
os outros cinco perfis foram compilados, sem alegacao de execucao SMP/hardware.
O payload A3 e o ELF selado do repositorio; nao e uma nova recompilacao do payload.

```bash
. "$HOME/.cargo/env"
LD_LIBRARY_PATH=/workspace/scratch/u41-qemu/usr/lib/x86_64-linux-gnu \
python3 -B tools/check-integration-baseline.py \
  --output /workspace/scratch/sec01-bootinfo/reproduce \
  --target-dir /workspace/scratch/sec01-target \
  --qemu /workspace/scratch/u41-qemu/usr/bin/qemu-system-x86_64 \
  --qemu-data-dir /workspace/scratch/u41-qemu/roms \
  --ovmf-code /workspace/scratch/u41-qemu/usr/share/OVMF/OVMF_CODE_4M.fd \
  --ovmf-vars /workspace/scratch/u41-qemu/usr/share/OVMF/OVMF_VARS_4M.fd
```

Usar sempre um output ainda inexistente. O diretorio efetivo desta campanha foi
`/workspace/scratch/sec01-bootinfo/campaign`. Cada ciclo usa firmware vars novo,
ESP somente de leitura e um limite de 90 s. O runner para apos os marcadores e
dois segundos de observacao; tres ciclos nao constituem soak prolongado.

O [manifesto](../../kernel/logs/solo-integration/sec01-bootinfo/manifest.json)
conserva 50 artefactos: recibo, comandos, logs, ELF, imagem, pesquisa de trabalho
existente, witness anterior, patch, layout e formatacao. O coletor revalida as
fontes e os resultados. A verificacao de entrega num HEAD limpo e:

```bash
python3 -B kernel/logs/solo-integration/sec01-bootinfo/verify.py
```

O recibo desse HEAD fica em `/workspace/scratch/sec01-bootinfo/delivery-receipt.json`.
A evidencia nativa cobre apenas o recorte declarado. A regressao anterior e
estrutural; nao se executou UB para produzir um crash. RUN-01, os outros itens
SEC-01, a integracao entre linhas e as campanhas KVM/hardware continuam abertos.
