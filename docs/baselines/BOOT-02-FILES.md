# BOOT-02 — Carregamento limitado dos ficheiros de arranque

Frente fix/boot02-bounded-file-loading; partida 21ea0e44b6306085831bc21d340013d0a05ef902,
destino solo-integration. Trata F-BH2-6 e a leitura exata dos bytes anunciados.
E uma preparacao para verificar a extensao do kernel em F-BH2-1; nao resolve
essa reserva fisica, as colisoes de ABI nem os outros bloqueios do AGENTS.md.

O produtor anterior usava Vec de tamanho indicado pelo firmware, sem limite,
e ignorava a contagem devolvida por Read. A regressao estrutural falhou nessa
fonte. A pesquisa de variantes e a fonte anterior ficam conservadas.

O modulo file_load aplica os limites antes da alocacao: kernel 32 MiB, initrd
32 MiB, initramfs 64 MiB. Zero e recusado. Usa conversao verificada e limita a
capacidade representavel de Vec, try_reserve_exact e leitura ate perfazer o
tamanho anunciado. EOF prematuro, erro e contagem impossivel recusam o resultado;
nao devolve uma cauda preenchida com zeros como se tivesse sido lida.

Estes sao limites por ficheiro do perfil atual de bringup com 256 MiB, com
margem sobre a imagem validada. Nao sao um orcamento agregado nem promessa de
memoria disponivel; alocacoes posteriores de paginas podem tambem recusar.
Perfis maiores devem rever os limites e validar o seu orcamento explicitamente.
Nao se certifica estabilidade de um ficheiro alterado durante a leitura.

So NOT_FOUND permite omitir uma imagem opcional. Um ficheiro presente mas
vazio, excessivo, malformado ou ilegivel interrompe o arranque com diagnostico.
Nao se alteram BootInfo, syscalls, grants ou o formato dos ficheiros.

Os testes usam o modulo de producao para limites, fragmentacao, EOF, falhas,
conteudos zero e capacity overflow sem provocar esgotamento real de RAM. A
campanha integrada recompila os seis perfis, bootloader/init e executa tres
arranques TCG smp1 A3. Um segundo runner usa copias da mesma imagem com ficheiros
esparsos excessivos para verificar recusas reais pelo FileInfo de OVMF antes
de iniciar o kernel. Resultados e estados serao atualizados apos a execucao.
