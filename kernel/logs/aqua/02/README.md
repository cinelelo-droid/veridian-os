# Aqua — evidência TCG nativa da integração AQ01-06 (lane A, ronda 4)

Corrida: `tools/run-aqua-tcg.py --icount 3` em hark/aqua-desktop @ d9ceccbcb
(merges 09abf7d41 aqua-render + 0a8063189 aqua-type + correção de banda).
Resultado do harness: `AQUA native TCG session PASS`; gates de pilha
U73-U85 (`emitted stack-reservation controls`) PASS durante o build.

Capturas (QMP screendump 800x600, inspecionadas):
- `desktop.png` — Terminal no arranque.
- `files-window.png` — Ficheiros (F2).
- `notes-window.png` — Notas (F7).
- `launcher.png` — lançador (F8).

## O que as capturas mostram
- AQ05 (Inter, AA, acentos PT: "Ficheiros", "Cálculo", "Definições") e
  AQ06 (ícones de app em squircle com gradiente, símbolos) estão ativos
  nativamente.
- A janela tem cantos arredondados e semáforos, mas **sem sombra suave do
  compositor nem vibrancy** no menu bar/Dock.

## Achado nativo: o compositor AQ02-04 não arranca neste boot
Linha série: `[AQUA] arena unavailable: retype refused; direct composition`.
Causa (verificada no log do kernel): `[CAP] Created Framebuffer Untyped at
slot 21 for phys 0x80000000 (size_bits=21)`. O kernel expõe o framebuffer
UEFI como Untyped com floor-log2 do tamanho GOP (F-CNODE-1-4: nunca mais do
que o framebuffer real). Com o modo GOP do OVMF (~800x600x4 ≈ 1,9 MB) isso dá
**2 MiB**, que o frame visível (IoMem@43) já consome; o retype do segundo
frame (IoMem@44, a arena VRAM fora do ecrã) é recusado e o console cai,
corretamente, para composição direta.

Consequência: AQ02 (superfícies/compositor), AQ03 (sombras) e AQ04
(vibrancy) estão verificados em host (32/32) mas **não são exercidos
nativamente** nesta configuração; AQ10/AQ11 (que compõem pela mesma arena)
também não.

Saídas possíveis (não feitas nesta ronda — mexem em kernel/harness):
1. Arrancar o OVMF num modo GOP ≥ 4 MiB (p.ex. `-device VGA,xres=1280,yres=800`
   ou EDID preferido) para o Untyped ter size_bits=22; o console continua a
   fixar 800x600 por DISPI. Precisa de confirmar que o OVMF reporta o tamanho
   do modo maior.
2. Conceder ao console uma arena de RAM normal (2 MiB) em vez de VRAM.
3. Expor o Untyped do framebuffer pelo tamanho do BAR (16 MiB) em vez do modo
   GOP — muda a decisão de segurança F-CNODE-1-4; precisa de revisão.

## Outras correções desta ronda
- `console staging exceeds its band` (validate U45): o merge AQ01-04 + AQ05-06
  levou o console.elf a 202 slots > banda 200 (1140..1340). Causa: cada pintor
  genérico em `Pixels` era monomorfizado 3x (NativePixels, StripPixels,
  SurfacePixels). `StripPixels`/`SurfacePixels` passaram a um só tipo
  `AquaPixels` (construtores `strip`/`surface`) → cabe na banda.
- `tools/aqua/check-aq05-host.py` incluía as fixtures aq01-04 (sem os módulos
  vector/vibrancy) e falhava a compilar; passa a ignorá-las (correm em
  `tools/check-aqua-host.py`). Host: aqua 32/32, AQ05/06 22/22.
