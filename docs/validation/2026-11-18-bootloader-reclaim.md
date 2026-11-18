# BOOT-02 / F-BH2-5 — libertar a memória BootloaderReclaimable

Data: 18/11/2026. Ramo: `fix/pmm-bootloader-reclaim` (base
`solo-integration` `beada4ab9a42d40a21b501592aa04f3e9c82b89b`).
Achado: `F-BH2-5` do ledger Wave 1, com instância equivalente na baseline
Solo: `kernel/src/mm/pmm.rs::init_with_reservations` apenas liberta regiões
`Usable`; as páginas UEFI `BOOT_SERVICES_CODE/DATA` que o bootloader marca
como `MemoryRegionKind::BootloaderReclaimable` ficam banidas do pool livre
para todo o tempo de vida do kernel, apesar de já estarem mapeadas no
direct physical map (`calculate_total_physical` conta-as como RAM).

## Correção

- `BuddyAllocator::reclaim_bootloader_regions(memory_map, reserved)`:
  percorre as regiões `BootloaderReclaimable`, aplica o mesmo clamp
  sub-1MiB e alinhamento a página de `init_with_reservations`, e recorta
  contra as mesmas reservas do boot (clamp conservativo para fora, por
  ordem de início), adicionando os segmentos sobreviventes ao pool
  (`add_region` + `total_frames`). Devolve o número de frames libertados.
  Não toca em `AcpiReclaimable`/`AcpiNvs`/`Reserved`/`RuntimeServices`:
  o achado é exclusivamente a classe BOOT_SERVICES_*.
- `mm::init`: após o self-test de reservas, chama o reclaim com a mesma
  fatia `reserved[..rc]` e regista `[PMM] bootloader reclaimable: N frames
  released`. Sem esta passagem explícita, nenhuma página é libertada —
  o comportamento por omissão não muda para quem não chamar.
- Espelho host: acrescentada a variante `BootloaderReclaimable` ao
  facade `boot_info` do harness r01a (a produção usa o `shared/`
  verdadeiro; discriminantes do espelho são posicionais e só usados nos
  testes).

## Gates executados

- Testes host novos
  (`kernel/tests/r01a-host/src/phase2_tests/pmm_bootloader_reclaim.rs`):
  **3/3 passed** — (a) libertação exata + conservação + auto-teste de
  reservas + dupla-alocação zero com alocação exaustiva; (b) exclusão de
  `AcpiReclaimable`/`Reserved`/sub-1MiB; (c) reservas dentro da região
  reclaimable mantidas (região totalmente coberta liberta 0; reservação
  central liberta só as franjas).
- Suite host completa (mesmo comando do registo de gates da baseline):
  **951 passed; 0 failed; 19 ignored** (948 da baseline + os 3 novos); 19
  doctests passed.
- `cargo build -p veridian-kernel --target x86_64-unknown-none --features
  bringup-self-tests`: **Finished** sem erros.

## Limitações e gates em falta

- **Sem QEMU/TCG neste ambiente**: o arranque não foi executado; o log
  `[PMM] bootloader reclaimable: N frames released` não foi observado em
  VM e a libertação real não foi demonstrada em runtime. O PR é
  **draft e bloqueado** até um smoke TCG passar com este ramo.
- A passagem exige que o bootloader já tenha chamado `ExitBootServices`
  antes da entrada do kernel (verdade no fluxo atual: o bootloader marca
  BOOT_SERVICES_* precisamente porque já saiu das boot services); se um
  futuro perfil mantiver boot services vivas, esta passagem tem de ser
  condicionada.
- Não certifica: SMP, KVM, hardware, AcpiReclaimable tardio
  (fora do âmbito do achado), nem a recuperação de BOOT_SERVICES ao estilo
  do registo SEC-01 Kernel Memory (as páginas passam a ser usáveis, não
  há mecanismo de devolução).
