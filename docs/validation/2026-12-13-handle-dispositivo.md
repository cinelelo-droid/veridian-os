# Handle de dispositivo: reutilização de slot após revogação (F-VIO-1)

Lane `devhandle`, 2026-12-13.

## Veredicto

**VULNERÁVEL** antes desta correcção; **corrigido** (ver abaixo).

A tabela `VIRTIO_DEVICES` liberta o slot em `teardown_device` (a23a635b2, F-VIO-1),
mas nada ligava a capability ao ocupante do slot: não havia geração/época, e a
revogação não percorre a CDT.

## Evidência (pré-correcção)

- Handle = `Capability{cap_type: VirtioDevice, object_ref: <índice cru>}`, `object_gen = GEN_NONE`
  (`kernel/src/virtio/handoff.rs` `mint_device_capability`; claim mint em `cap/space.rs` `ClaimSlot::DeviceHandle`).
- Revogação do dispositivo: `handoff::revoke_device` -> `teardown_device` faz `table[idx] = None`
  (`handoff.rs`, fim de `teardown_device`). Não toca na CDT, no registo de ownership nem nos
  CSpaces: a cap, a aresta CDT, o binding e a claim ficam vivos (só `note_swept_cap` liberta o
  latch, e só em varrimentos de CDT).
- Resolução: `device_cfg` (`cap/space.rs`, `with_entry(cap.object_ref, ..)`) obtém o BDF do
  ocupante *actual* do índice; a verificação de ownership usa o `DeviceId` do binding da cap
  (BDF antigo, ainda pertencente ao chamador). Resultado: cap antiga + dono antigo + BDF novo.
  O mesmo padrão em `msi_bind` e nas portas DMA (`with_entry(device_cap.object_ref ..)`,
  attach/detach/program/unbind/anchor) e nos syscalls `SYS_VIRTIO_*`
  (`lookup_typed_cptr` + `table[cap.object_ref]`), que nem verificam ownership.
- Caminho de exploração: domínio A tem handle do dispositivo X (índice i), X é revogado
  (round-trip verdict, `syscall/mod.rs` `virtio_roundtrip_result`), outro dispositivo Y regista-se
  em `register_device` e ocupa i. A, com o mesmo cptr, lê config space de Y, escreve
  PCI_COMMAND (bus master/MEM/IO) e máscara MSI-X de Y, e opera attach/DMA/queue sobre Y sem claim.
- Alcance actual: `register_device` só é chamado em `virtio/boot_selftest.rs` (arranque), pelo que
  a exploração exige registo pós-revogação; é uma invariante em falta, latente.
- Cópias/derivadas noutros CSpaces: partilham `object_ref` e o binding da claim, logo o mesmo defeito.

## Correcção

- `cap/space.rs`: `virtio_handle_names_live_entry(&Capability)`. Para handle não marcado
  (`CLAIM_HANDLE_TAG` ausente) com binding: o `DeviceId::Pci` do binding tem de igualar o BDF do
  ocupante actual do slot e a geração da claim ligada tem de ser a viva (`owner_of`). Slot vazio ou
  BDF diferente: recusa. Handles inertes (marcados) passam (não usam índice). Sem binding:
  comportamento anterior (as mints de produção, `SYS_VIRTIO_BIND` e claim, ligam sempre; `device_cfg`
  e `msi_bind` já exigem binding).
- Aplicada em `device_cfg`, `msi_bind`, nas 6 portas DMA que resolvem `device_cap`, e em
  `syscall/helpers.rs::lookup_typed_cptr` (cobre todos os `SYS_VIRTIO_*` sem tocar nos corpos
  congelados de `syscall/mod.rs`).
- Limitação: um slot reutilizado pelo *mesmo* BDF continua a resolver para o mesmo dispositivo
  físico, ainda sob a claim viva do mesmo dono (sem ganho de autoridade).
  Teardown da CDT/claim na revogação fica fora do âmbito.

## Testes

- `r32_1::tests::device_cfg_stale_handle_never_resolves_a_reused_slot` (novo): revoga, re-regista
  outro BDF no mesmo índice, leitura e escrita via handle antigo recusadas.
- `device_cfg_refuses_an_inactive_working_entry` re-apontado para a recusa tipada de handle obsoleto.
- Pins de linhas re-apontados ("Re-aim (orch4-dev)"): `pins::SPACE_RS_LOC` 19_122 -> 19_225 e
  audits dependentes.

## Validação

`cargo build -p veridian-kernel --target x86_64-unknown-none` OK. `ABI_FREEZE_REPLAY_BASE=HEAD
tools/check-abi-freeze.sh`: PASS (superfície idêntica). Sem a base de replay o script falha
também sem esta alteração (proveniência histórica, pré-existente neste worktree).
Suite r01a completa: ver relatório da lane.
