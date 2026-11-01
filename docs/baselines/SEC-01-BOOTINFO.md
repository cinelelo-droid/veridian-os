# SEC-01 — Inicializacao tipada de BootInfo (F-BH2-7)

Destino: solo-integration. Partida: `6e4619a86df030f595506ae7a240e898e5806dd9`,
com o recorte BASE-01 ja validado. Frente: fix/sec01-bootinfo-initialization.
O achado F-BH2-7 e revalidado no produtor de BootInfo deste ramo; a sua disposicao
no ledger Wave 1 e a integracao nas outras linhas continuam independentes.

O bootloader formava `&mut BootInfo` sobre paginas LOADER_DATA sem inicializar
o objeto. MemoryRegionKind, PixelFormat e os Option do handoff exigem tags
validas; o produtor nao pode depender dos bytes deixados pelo firmware.
O mesmo padrao foi encontrado nas tres linhas principais e nos nove conteudos
distintos de bootloader da pesquisa em 1657 referencias remotas/arquivadas.
Essa pesquisa identifica texto e nao certifica equivalencia funcional.

BootInfo::empty constroi um estado Rust totalmente inicializado, sem recursos
ativos. A magic zero recusa is_valid ate o produtor preencher a entrega.
BootInfo::initialize_in recebe MaybeUninit e escreve esse valor antes de
retornar uma referencia tipada. O bootloader so cria a referencia inicial a
MaybeUninit, sobre paginas exclusivas, alinhadas e com tamanho suficiente.
Mantem a publicacao posterior de MAGIC e os dados reais das reservas/recursos.

Nao se alteram campos, repr, discriminantes, layout, syscalls ou grants.
O contrato x86_64 fixado pelo toolchain conserva 6712 bytes, alinhamento 8 e
todos os quinze offsets anteriores. A inicializacao e de valores Rust; nao
promete zerar padding nem os payloads inativos de Option para serializacao.

A regressao estrutural falhou na fonte anterior sem executar uma referencia
invalida. Os testes usam a definicao real de shared/src/boot_info.rs, nao o
facade de PMM do harness. Cobrem estado vazio, quatro padroes de memoria suja,
identidade do endereco, canarios, reinicializacao de recursos ativos, todas
as 24 reservas e recusa de overflow, alem de layout e ordem no produtor.

A campanha integrada usa tools/check-integration-baseline.py com um novo
diretorio de output, sem --image-from: a fonte de bootloader/shared mudou,
pelo que os gates e a imagem antigos nao sao reutilizaveis. Inclui suites
host/componentes, seis builds de kernel, bootloader/init e tres ciclos TCG
smp1 A3, nas mesmas condicoes declaradas em BASE-01. Resultados, fontes e
falhas originais serao conservados apos a execucao. Nao e prova KVM/hardware,
de shell ou de correcao dos restantes achados SEC-01/RUN-01.
