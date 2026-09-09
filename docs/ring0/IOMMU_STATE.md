# IOMMU state
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Fixar o limite atual de AMD-Vi, VT-d e DMA comum antes de qualquer passthrough.  Este documento reflete a auditoria `docs/ring0/R0_6_AMDV_I_AUDIT.md` (Phase 15.1) e as perguntas de design (Phase 15.2).  A Phase 15 nao alterou comportamento de runtime.

## Estado e âmbito

**Experimental.** O chain `iommu → iommu-smoke → iommu-program → iommu-program-confirm` está em `kernel/Cargo.toml:88-91`.  A Phase 15 compilou os gates com `cargo check --features iommu` e `--features iommu-program` (0 errors, warnings only), mas nunca ativou `iommu-program-confirm` nem escreveu em registos IOMMU de runtime.

**Sandbox:** QEMU/TCG apenas.  Evidência real de IOMMU/passthrough em hardware está host-gated; sem essa evidência não se avança para TE enablement ou atribuição de dispositivos.

## AMD-Vi

- IVRS/IVHD/IVMD: parseados em `kernel/src/acpi/ivrs.rs:69-245` — **Implemented**.
- Descoberta de unidades e preparação de device table / command buffer / event log: `kernel/src/iommu/amd_vi.rs:47-111` — **Implemented**.
- Programação de tabela bloqueada global: `program_blocked_unit` escreve DTEs bloqueadas em RAM e, com `confirm_te`, faz a sequência MMIO de enable em `amd_vi.rs:123-205` — **Partially implemented**.
- Programação de DTE por dispositivo (root→context / DTE por BDF): `attach_and_program_device` devolve `Ok(())` no ramo AMD (`kernel/src/iommu/mod.rs:879-887`) — **Missing**.
- Map/unmap de page tables (second-level): `amd_vi.rs:288-323` — **Implemented** mas desligado de qualquer device real por falta de DTE por dispositivo.
- Flush IOTLB global: `amd_vi.rs:365-427` — **Partially implemented** (global, não por domínio).
- Fault handling: leitura de `STATUS` apenas (`amd_vi.rs:350-353`) — **Missing**.
- Interrupt remapping: `IntRemapEn` não está no `encode_control_enable` (`amd_encoding.rs:201-204`) — **Missing**.

## Intel VT-d

- DMAR/DRHD/RMRR: parseados em `kernel/src/acpi/dmar.rs:63-267` — **Implemented**.
- Descoberta e preparação de root/context tables: `kernel/src/iommu/intel_vtd.rs:62-105` — **Implemented**.
- Programação de tabela bloqueada e enable de tradução: `intel_vtd.rs:108-189` — **Partially implemented** (confirmação por `iommu-program-confirm`, host-gated).
- Programação de contexto por dispositivo: `program_device_context` em `intel_vtd.rs:411-508` — **Implemented** mas não ativado por omissão.
- Map/unmap de second-level tables: `intel_vtd.rs:346-365` / `:369-381` — **Implemented**.
- Flush IOTLB global: `intel_vtd.rs:525-536` — **Partially implemented** (global, não por domínio).
- Fault handling: leitura de FSTS/FRCD em `intel_vtd.rs:513-519`; só log — **Missing**.
- Interrupt remapping: `GCMD.IRE` e `ECAP` IR não verificados — **Missing**.

## Camada comum

- `IommuManager`: `kernel/src/iommu/mod.rs:153-160` mantém unidades, domínios, assignments e table pages.
- Domínio bloqueado: `create_blocked_domain` em `mod.rs:245-263`; `set_blocked_domain` atribui devices ao domínio bloqueado — **Partially implemented**.
- Domínio autorizado: `create_authorized_domain` em `mod.rs:461-480`; `bind_domain_authority` em `:433-442` — **Partially implemented** (não é objeto CSpace/CDT).
- Map/unmap dry-run: `map_iova` / `unmap_iova` sem `iommu-program` devolvem `UnsupportedMapping` (`mod.rs:275-307`) — **Missing** para runtime default.
- Map/unmap com `iommu-program`: `map_iova`/`unmap_iova` em `mod.rs:312-431` chamam backend — **Implemented**.
- `flush_iotlb`: stub sem `iommu-program` (`mod.rs:446-449`); backend com `iommu-program` (`mod.rs:454-459`) — **Partially implemented**.
- `selftest` (`selftest.rs:1-215`): gated `iommu-program`; faz round-trip e fault-path — **Partially implemented** (evidência real host-gated).

## Gates antes de tradução/passthrough (disposições auditadas)

> GPU passthrough não pode começar antes destes gates.

| Gate | Disposição | Justificação essencial |
|---|---|---|
| 1. ownership exclusivo | Partially implemented | `VirtioDevice` cap existe (`capability.rs:147-156`), mas não há `DmaDomain` cap; DTE por dispositivo AMD falta; re-atribuição não limpa contexto anterior. Ver `F-15-1`, `F-15-2`, `F-15-3`. |
| 2. domain lifecycle | Missing | `DmaDomain` é memória interna do `IommuManager` (`mod.rs:162`); não é objeto CSpace/CDT e não tem teardown rank. Ver `F-15-4`, `F-15-5`. |
| 3. map/unmap | Partially implemented | Page-table code existe, mas não exposto por cap; AMD não tem device attach. Ver `F-15-2`, `F-15-6`. |
| 4. IOTLB invalidation | Partially implemented | Flush global funciona (`mod.rs:454-459`, backends), mas sem invalidação por domínio/IOVA. Ver `F-15-7`. |
| 5. fault handling | Missing | `fault.rs` só faz log; sem handler nem politica. Ver `F-15-8`. |
| 6. interrupt remapping | Missing | IR/IntRemapEn não modelado; MSI/MSI-X circula sem tradução. Ver `F-15-9`. |
| 7. reset/quarantine | Partially implemented | Tabela bloqueada global existe; falta API per-device. Ver `F-15-10`. |
| 8. recovery | Missing | Nenhum `recover`/`reset` nem notificação ao dono. Ver `F-15-11`. |
| 9. hardware test controlado | Partially implemented | `selftest.rs` + host tests cobrem codificação e parsing; evidência real de atribuição AMD-Vi está host-gated. Ver `F-15-12`. |

O detalhe completo, com `file:line` por cada alegação, está em `docs/ring0/R0_6_AMDV_I_AUDIT.md`.

## Gap list `F-15-x` (resumo)

| ID | Descrição | Severidade |
|---|---|---|
| F-15-1 | Sem cap dedicado `DmaDomain`; ownership é broker-mediated | Blocker |
| F-15-2 | Programação de DTE por dispositivo em AMD em falta | Blocker |
| F-15-3 | Re-atribuição não limpa contexto hardware anterior | High |
| F-15-4 | `DmaDomain` não é objeto CSpace/CDT, sem teardown | Blocker |
| F-15-5 | Decisão de lifecycle de domínio dentro/fora de R0.5 §9 | Design |
| F-15-6 | Map/unmap não exposto por capabilities de utilizador | High |
| F-15-7 | Flush IOTLB é global, não por domínio/IOVA | Medium |
| F-15-8 | Sem fault handler / politica de resposta | Blocker |
| F-15-9 | Sem interrupt remapping | High |
| F-15-10 | Sem API per-device de reset/quarantine | High |
| F-15-11 | Sem recovery path de fault | Blocker |
| F-15-12 | Evidência real de teste AMD-Vi está host-gated | Medium |

## Limitações, decisões pendentes e atualização

- Não existem capabilities DMA/MMIO de utilizador, ownership de device com
  revogação por CDT, ou recovery.  Ver `R0_6_AMDV_I_AUDIT.md` secção 5
  (DQ-1..5) para as perguntas de design que a Phase 16 deve responder.
- Passthrough, atribuição de device e `iommu-program-confirm` continuam
  proibidos até que R0.6 e R0.7 fechem os gates acima com evidência real.
- Atualizar este documento antes de qualquer habilitação de TE, atribuição de
  device ou exposição de DMA a Ring 3.
