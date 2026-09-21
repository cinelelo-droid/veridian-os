# IOMMU state
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Fixar o limite atual de AMD-Vi, VT-d e DMA comum antes de qualquer passthrough.  Este documento reflete a auditoria `docs/ring0/R0_6_AMDV_I_AUDIT.md` (Phase 15.1) e as perguntas de design (Phase 15.2).  A Phase 15 nao alterou comportamento de runtime.

## Estado e âmbito

**Experimental.** O chain `iommu → iommu-smoke → iommu-program → iommu-program-confirm` está em `kernel/Cargo.toml:88-91`.  A Phase 15 compilou os gates com `cargo check --features iommu` e `--features iommu-program` (0 errors, warnings only), mas nunca ativou `iommu-program-confirm` nem escreveu em registos IOMMU de runtime.

**Sandbox:** QEMU/TCG apenas.  Evidência real de IOMMU/passthrough em hardware está host-gated; sem essa evidência não se avança para TE enablement ou atribuição de dispositivos.

**Fase 18:** as superfícies de software do contrato R0.6 (objeto `DmaDomain`, syscalls 60–66, attach/detach de livro-razão) estão implementadas e verificadas em host; as transições de hardware (programação de DTE/contexto, IOTLB, IR, faltas reais) continuam desligadas e host-gated.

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
| 1. ownership exclusivo | Partially implemented | `DmaDomain` cap existe (`capability.rs:147-156` + `cap/space.rs`); re-atribuição segue §6.6 (quiesce+detach); DTE por dispositivo AMD continua sem implementação. Ver `F-15-1`, `F-15-2`, `F-15-3`. |
| 2. domain lifecycle | Partially implemented | `DmaDomain` é objeto CSpace/CDT (`cap/space.rs`) com teardown rank `Vcpu→Vm→DmaDomain→GuestMemory`; hardware teardown continua host-gated. Ver `F-15-4`, `F-15-5`. |
| 3. map/unmap | Partially implemented | `SYS_DMA_MAP`/`UNMAP` expõem o contrato; a programação de page-table continua atrás de `iommu-program`. Ver `F-15-2`, `F-15-6`. |
| 4. IOTLB invalidation | Partially implemented | Flush global existe; invalidação por domínio/IOVA continua design-gated. Ver `F-15-7`. |
| 5. fault handling | Partially implemented | `dma_domain_process_fault`/`GETFAULT` codificam o contrato; faults reais continuam host-gated. Ver `F-15-8`. |
| 6. interrupt remapping | Missing | IR/IntRemapEn não modelado; MSI/MSI-X circula sem tradução; `dma_domain_attach_device` recusa fechado. Ver `F-15-9`. |
| 7. reset/quarantine | Partially implemented | Quiesce + quarantine on teardown implementados; API per-device reset/quarantine continua por implementar. Ver `F-15-10`. |
| 8. recovery | Missing | Recreate via CDT revoke está disponível; `recover`/`reset` explícito e notificação ao dono continuam por implementar. Ver `F-15-11`. |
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

## Atualização da Phase 18 — implementação do contrato R0.6 (superfícies de software)

A fase 18 implementou o contrato ratificado-amendado R0.6 em código, **sem alterar o corpo ratificado** de `R0_6_IOMMU_DESIGN.md` e **sem ativar qualquer caminho de hardware** (`iommu-program`/`iommu-program-confirm` continuam desligados no perfil default):

1. **Objecto `DmaDomain` em CSpace/CDT** (A1, commit 58e3adb1): `CapType::DmaDomain` = 17, direitos `READ|WRITE|GRANT|REVOKE` (EXECUTE rejeitado), `object_ref` identifica a tabela `dma_domains`; criação restringida por capacidade e autoridade; `broker_token` (A-18-1) mintado a partir do `MemoryDomainId`.
2. **Map/unmap de `Frame`** (A2, commit 0916ce37): `SYS_DMA_MAP`/`UNMAP` (62/63) com regra perms-aware; `FrameObject.dma_ref_count` preserva a contagem de referências.
3. **Quiesce + teardown rank** (A3, commit 6e9481df): `SYS_DMA_DOMAIN_QUIESCE` (61) com preflight refuse-with-zero-mutation; teardown rank `Vcpu -> Vm -> DmaDomain -> GuestMemory` em `destroy_cspace` com `DestroyCspaceReport.dma_domains_freed`.
4. **Fault surface** (A4, commit 7ba2c393): `SYS_DMA_DOMAIN_GETFAULT` (66), `dma_domain_process_fault`, storm budget, notificação ao dono (word0+label, sem caps).
5. **Attach/detach contract** (B1, commit 2e4460fa): `SYS_DMA_ATTACH_DEVICE` (64) / `SYS_DMA_DETACH_DEVICE` (65); apresentação de autoridade via cap `VirtioDevice` não tagueado resolvido pela entrada `VIRTIO_DEVICES` ativa; kernel recolhe `IommuAssignmentInput` internamente (A-17-a) e consulta `DeviceBroker::may_be_assigned`; o gate de interrupt remapping (§5.1) recusa fechado com `UnsupportedBackend`; nenhum dispositivo real é anexado.
6. **Closure** (D1, este commit): `PLAN-PHASE18.md` ledger completo, `IOMMU_STATE.md`, `RING0_ROADMAP.md` e adendo de implementação em `R0_6_IOMMU_DESIGN.md`.

A tabela de gates acima foi atualizada apenas para refletir a existência do caminho contratual; a programação de DTE/contexto, IOTLB per-domain, interrupt remapping, faltas reais e passthrough continuam **implementation/hardware-gated** ou **Missing**. `F-15-2` e `F-15-12` permanecem abertos. O sandbox continua **QEMU/TCG**; todos os testes de host são lógica pura sobre estruturas sintéticas. Não se afirma suporte de hardware, passthrough ou AMD-Vi/VT-d ativos.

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

## Atualização da Phase 34 — release claim-autorizado do binding de boot (status)

A fase 34 entregou o handoff do binding de DMA mantido pelo boot, **sem
alterar o corpo ratificado** de `R0_6_IOMMU_DESIGN.md` e sem criar nova
linha ABI (DQ-34-3(a) — release interno à porta de attach):

1. **`IommuManager::assignment_domain(bdf)` + `release_held_binding`**
   (34.1): survey da atribuição viva; recusa tipada em DID ausente,
   blocked (no-op `Ok`) ou domínio estrangeiro (`PermissionDenied`);
   gate de vivacidade — `mappings` vazio E `queue_armed` falso — com
   binding vivo recusado tipado (`UnsafeToEnable`), nunca aproximado
   (P34-R2); `detach_and_deprogram` — IRTE drop + CE re-point
   blocked + invalidate por domínio — estritamente antes de
   `set_blocked_domain`; journal `[P34-RELEASE] bdf=… old_did=…
   new_did=blocked`.
2. **Seat na porta `SYS_DMA_ATTACH_DEVICE`** (34.2): após
   `issue_dma_attachment` (a autorização por claim — o predicado
   same-owner/geração provado em 33.4b) e `open_authorized_domain`,
   imediatamente antes de `attach_and_program_device` (que
   re-programa o IRTE que o release derrubou); falha de attach
   pós-release estaciona o device no domínio blocked + journal
   (DQ-34-4(a) — sem restore: um binding ressurgido após o claim
   ser retirado é desonesto); `entry.iommu_domain` re-carimbado no
   sucesso (P34-R3).
3. **Evidência TCG 34.3** (`ptvblk` + `intremap=1`, 3/3
   determinístico): `P34-RELEASE old_did=2 new_did=0` → `context
   programmed did=3` → `pt vblk attach=Ok` → `pt vblk detach=Ok`.
   Sob `intremap=0` o gate §5.1 de IRTE ainda recusa primeiro
   (`rc=0xfffffffffffffff9`, `p34_release_count=0`, binding de boot
   intacto — recusa sem efeitos colaterais).
4. **Artefacto mantido pelo kernel:** o domínio 2 do boot permanece
   sem `DmaDomainObject` — nenhuma porta pode nomeá-lo (a mesma
   ausência de cap que o tornou liberável); re-attach à identidade
   do domínio de boot é impossível pós-handoff (DQ-34-2(a), exceção
   §5.2 documentada). Revoke de claim dentro da janela
   release→attach é inalcançável — o corpo inteiro da porta corre
   sob o único `CAP_SPACE.lock()`.

As pernas K (32-K1..K5 + 33-K1..K3 + 34-K1 — o milestone N1/net do
roadmap, verbatim) permanecem K-pending, run-ready em
`kernel/logs/r34-k/NOTES.md`. As limitações acima continuam válidas —
o handoff do binding vivo (drain + fault-probe) permanece Phase 35
(roadmap 35.3); contenção real continua **hardware-gated** e a
sandbox continua **QEMU/TCG**.
