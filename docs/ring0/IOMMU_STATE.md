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
| F-15-1 | design-closed: `CapType::DmaDomain` proposto em `R0_6_IOMMU_DESIGN.md` §2.1 (A16-D-1) | Blocker |
| F-15-2 | implementation/hardware-gated: contrato de programação de DTE por dispositivo em `R0_6_IOMMU_DESIGN.md` §6.9/§8, mas sem implementação | Blocker |
| F-15-3 | design-closed: re-atribuição requer `quiesce` + `detach` do domínio anterior, `R0_6_IOMMU_DESIGN.md` §6.6 (A16-D-13) | High |
| F-15-4 | design-closed: `DmaDomain` é objeto CSpace/CDT com `object_ref`/CDT, `R0_6_IOMMU_DESIGN.md` §3.1/§3.4 (A16-D-1) | Blocker |
| F-15-5 | design-closed: lifecycle compõe com R0.5 §9, `R0_6_IOMMU_DESIGN.md` §3 (A16-D-6, A16-D-7) | Design |
| F-15-6 | design-closed: map/unmap/attach são operações no cap `DmaDomain`, `R0_6_IOMMU_DESIGN.md` §2.6 | High |
| F-15-7 | design-closed: invalidação per-domain/IOVA, global flush como fallback, `R0_6_IOMMU_DESIGN.md` §5.5 (A16-D-11) | Medium |
| F-15-8 | design-closed: first-fault quarantine, política de resposta, `R0_6_IOMMU_DESIGN.md` §4 (A16-D-8) | Blocker |
| F-15-9 | design-closed: interrupt remapping é pré-condição, G3 bypass documentado, `R0_6_IOMMU_DESIGN.md` §5.1/§5.2 (A16-D-10) | High |
| F-15-10 | design parcial: quarantine-on-failure definido em `R0_6_IOMMU_DESIGN.md` §3.3/§4.9; API per-device reset/quarantine continua por implementar | High |
| F-15-11 | design-closed: recovery = destroy + recreate, `R0_6_IOMMU_DESIGN.md` §4.7 | Blocker |
| F-15-12 | implementation/hardware-gated: teste real AMD-Vi continua host-gated, `R0_6_IOMMU_DESIGN.md` §6.7/§8 | Medium |

---

## Atualização da Phase 16 — design R0.6

A fase 16 produziu `docs/ring0/R0_6_IOMMU_DESIGN.md` (**UNRATIFIED**, veredito do arquiteto pendente). O documento resolve DQ-1..5, atribui A16-D-1..13, e dispõe os gaps F-15-x. Os estados auditados das gates (Partially implemented / Missing / Implemented) neste documento **não** mudaram; a fase 16 foi apenas documental.

### Ponteiros por gate

| Gate | Pergunta de design resolvida | Ponteiro em `R0_6_IOMMU_DESIGN.md` |
|---|---|---|
| 1 (ownership) | DQ-1 object model, DQ-5 re-assignment | §2.1 (`DmaDomain` cap), §6.6 (re-assignment), §6.2/§6.3/§6.4 (Track-A) |
| 2 (domain lifecycle) | DQ-2 lifecycle vs R0.5 §9 | §3.1 (rank), §3.2 (quiescence), §3.3 (teardown), §3.4 (delegation) |
| 3 (map/unmap) | DQ-1 capability surface | §2.5 (Frame auth), §2.6 (proposed syscalls) |
| 4 (IOTLB invalidation) | DQ-4 + F-15-7 | §5.5 (per-domain/IOVA) |
| 5 (fault handling) | DQ-3 | §4 (fault/recovery) |
| 6 (interrupt remapping) | DQ-4 | §5.1/§5.2 (IR boundary) |
| 7 (reset/quarantine) | DQ-3 + DQ-2 | §3.3 (quarantine on teardown), §4.9 (quarantine policy) |
| 8 (recovery) | DQ-3 | §4.7 (recovery path) |
| 9 (hardware test) | DQ-5 (Track-A) | §6.7 (Track-A remaining work), §8 (F-15-12) |

### Host-gated opens (reproduzidos verbatim)

1. KVM/multi-AP PI donation/ordering under contention.
2. I.3B multi-AP KVM matrix (WS4-CANON-1 + T1 storm).
3. Real `vmlaunch`/`vmrun`, INVEPT/SVM ASID flush, cross-CPU `vmclear`, multi-AP §9 teardown (R0.5 §7.5).
4. Any AMD-Vi hardware programming or DMA fault evidence — everything IOMMU in this phase is doc-level.
5. `F-15-2` (AMD per-device DTE programming) and `F-15-12` (real AMD-Vi hardware test) — implementation/hardware gaps this phase specifies contracts for but cannot close.

### Classificação de gaps

- **Design-closed:** F-15-1, F-15-3, F-15-4, F-15-5, F-15-6, F-15-7, F-15-8, F-15-9, F-15-11.
- **Design parcialmente closed:** F-15-10 (quarantine policy closed; API implementation still open).
- **Implementation/hardware-gated:** F-15-2, F-15-12.

## Atualização da Phase 17 — Track-A prerequisites

A fase 17 entregou os três pré-requisitos ratificados em `R0_6_IOMMU_DESIGN.md` §6.7, **sem alterar o corpo ratificado** do design:

1. **Identidade BDF estável** (A1, commit 4c4527a): `DeviceId` → BDF segmentado; `DeviceAttachmentId` e `DeviceIdentity` derivam do BDF, não do índice da manifest.
2. **`IommuAssignmentPolicy`** (A2): avaliador puro em `kernel/src/platform/broker/policy.rs` que produz `Assignable` / `AssignableWithPeerGroup` / `Blocked` com base em identidade, cobertura IOMMU, topologia, ACS, peer groups e estados inseguros (SR-IOV/ARI/ATS/PRI/PASID). Não lê hardware; não chama `IommuManager`.
3. **`DeviceBroker::may_be_assigned`** (A3): gate tipado em `kernel/src/platform/broker/broker.rs` que conjuga o broker lifecycle (`may-be`) com o avaliador de política (`can-be`). Construção honesta via `PHASE2_STATE`/`PHASE2_BROKER` e referência `'static` do `spin::Once`.

Nenhum destes entregáveis altera os estados das gates listadas acima: continua a haver sem `DmaDomain` cap, sem programação de DTE por dispositivo, sem map/unmap de páginas de domínio autorizado, sem remapeamento de interrupções, sem tratamento de faltas, e sem qualquer enablement de passthrough. Os gates `F-15-2` e `F-15-12` mantêm-se **Implementation/hardware-gated**; evidência real de AMD-Vi/VT-d continua host-gated.

O sandbox continua a ser **QEMU/TCG**; todos os testes de host são lógica pura sobre estruturas sintéticas. Não se afirma suporte de hardware, passthrough ou AMD-Vi/VT-d ativos.

## Limitações, decisões pendentes e atualização

- Não existem capabilities DMA/MMIO de utilizador, ownership de device com
  revogação por CDT, ou recovery **em runtime**. O design R0.6 está
  `docs/ring0/R0_6_IOMMU_DESIGN.md` (**RATIFIED-AMENDED**, veredicto do
  arquiteto 2026-09-09 com cláusula A-16-5); ver também
  `R0_6_AMDV_I_AUDIT.md` secção 5 para a evidência.
- Passthrough, atribuição de device e `iommu-program-confirm` continuam
  proibidos até que R0.6 e R0.7 fechem os gates acima com implementação e
  evidência real de hardware.
- Atualizar este documento antes de qualquer habilitação de TE, atribuição de
  device ou exposição de DMA a Ring 3.
