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
| 1. ownership exclusivo | Partially implemented | `DmaDomain` cap existe (`capability.rs:147-156` + `cap/space.rs`); re-atribuição segue §6.6 (quiesce+detach); DTE por dispositivo AMD continua sem implementação. Ver `F-15-1`, `F-15-2`, `F-15-3`. 38.2 ptgpu (TCG): a via mintou para a classe GPU/input — `records` 0x2000/0x2800/0x3000 nos slots 136/144/152, `VMM_CLAIM_SPAN` 32..160, domínio por BDF, re-claim `gen=2` live; `attach=Ok` nunca alcançado — recusa tipada `Door rc=0xfffffffffffffff8` (handoff não registado — o lane 38.2b em curso). Disposição inalterada. |
| 2. domain lifecycle | Partially implemented | `DmaDomain` é objeto CSpace/CDT (`cap/space.rs`) com teardown rank `Vcpu→Vm→DmaDomain→GuestMemory`; hardware teardown continua host-gated. Ver `F-15-4`, `F-15-5`. |
| 3. map/unmap | Partially implemented | `SYS_DMA_MAP`/`UNMAP` expõem o contrato; a programação de page-table continua atrás de `iommu-program`. Ver `F-15-2`, `F-15-6`. 38.2 ptgpu (TCG): BARs GPU-class multi-chunk mapeados pelo mesmo contrato — gpu bar1 `leaves=1`, bar4 `leaves=4` a 2 MiB (A-38-1). |
| 4. IOTLB invalidation | Partially implemented | Flush global existe; invalidação por domínio/IOVA continua design-gated. Ver `F-15-7`. |
| 5. fault handling | Implemented — TCG-proven end-to-end no backend VT-d emulado (Phase 37) | A cadeia completa executou na milestone 37.2 (QEMU 6.2 `intel-iommu`): FRCD → delivered → `Quarantined`+`containment_confirmed` → registo tipado `SYS_DMA_DOMAIN_GETFAULT` → elegibilidade A-16-5 — o *veredicto*, não só o registo. Faltas em silício real continuam host-gated (a campanha AMD estacionada, 37-HW-3). Ver `F-15-8`. |
| 6. interrupt remapping | Missing | IR/IntRemapEn não modelado; MSI/MSI-X circula sem tradução; `dma_domain_attach_device` recusa fechado. Ver `F-15-9`. 38.2 ptgpu (TCG): MSI-X via IoMem claimado — gpu `vectors=3` bound+armed (`mc=0x80000000`/`readback=0x80028411`), inputs `vectors=2` recusam `BandExhausted rc=…ee`; IRTEs authored no VT-d emulado, `IntRemapEn` AMD continua não modelado. |
| 7. reset/quarantine | Partially implemented | Quiesce + quarantine on teardown implementados; API per-device reset/quarantine continua por implementar. Ver `F-15-10`. 38.2 ptgpu (TCG): teardown `steps=13` por device + re-claim `gen=2` exercidos na classe GPU/input. |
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

## Atualização da Phase 35 — drain do binding vivo + quiesce de domínio anexado (status)

A fase 35 entregou o ciclo de vida do binding vivo, **sem alterar o
corpo ratificado** de `R0_6_IOMMU_DESIGN.md` e sem criar nova linha
ABI (DQ-35-3(a) — desarme + fault-probe internos às portas
existentes):

1. **`quiesce_domain_devices(domain)` + `drain_held_binding(bdf,
   expected_did, space)`** (35.1, `iommu/mod.rs`): o quiesce
   cooperativo — CE→blocked por device + flush por domínio,
   `[P35-QUIESCE] did cleared` — e o braço vivo do release: par de
   vivacidade (`armed_notify_for_bdf` E `mappings` não-vazio) →
   binding ocioso delega a `release_held_binding` (o caminho
   `[P34-RELEASE]` preservado) → gate de provabilidade
   (`UnsafeToEnable` pré-leg, sem efeitos colaterais) →
   `disarm_queue_for_bdf` (o segundo escritor de `queue_armed` —
   limpa armed + corta `iommu_domain` num único hold da tabela) →
   `revoke_domain_mappings` → doorbell + fault-probe FSTS limitado
   (`[P35-PROBE]`, o passe `drain_faults`) → `detach_and_deprogram`
   SEMPRE (falha do probe → `HardwareTimeout`, denied-but-intact) →
   journal `[P35-DRAIN]`.
2. **As portas** (35.2, `cap/space.rs`):
   `SYS_DMA_DOMAIN_QUIESCE` sobre domínio anexado corre a perna de
   hardware real (`quiesce_attached_hardware_leg`, gated em
   `pre_lifecycle ∈ {Created,Active}` + anexado; veredito gravado uma
   vez em `DmaDomainClaim.hardware_quiesce`); `claim_drain_entry`
   corre a mesma perna dentro do hold `CAP_SPACE.lock()` do claim nos
   drain points ratificados (`SYS_PROCESS_EXIT`/`SYS_CNODE_REVOKE` —
   DQ-35-2(a): contextos door-boundary; a thread de reclaim dedicada
   G-19-1 permanece adiada) — domínio anexado revogado drena para
   `Quarantined`+confirmado → `complete_drain_entry` libera (o braço
   de cunha permanente fechado); a survey capless da porta de attach
   chama `drain_held_binding` (o release virou o delegado ocioso).
3. **Evidência TCG 35.3** (`ptvblk` + `intremap=1`, 3/3
   determinístico — a choreo de revoke-e-re-claim DQ-35-4(a)): gen-1
   leva o binding PHASE4 a vivo (`pt vblk live map`/`live armed`) →
   anchor-revoke → re-claim gen-2 → `[P35-PROBE] observed=true` →
   `[P35-DRAIN] bdf=0000:00:03.0 old_did=1 new_did=0 disarmed=true
   revoked=1 probe=true` → `pt vblk attach=Ok` → `[P35-QUIESCE]
   did=2 cleared=1` → `pt vblk quiesce=Ok` → `pt vblk detach=Ok` →
   `pt vblk gen2 quiesce=Ok`. Sob `intremap=0` o gate §5.1 recusa
   primeiro (`rc=0xfffffffffffffff9`, `p35_drain_count=0`,
   `p35_quiesce_count=0`, `p34_release_count=0` — binding vivo
   intacto); `pt` byte-idêntico.
4. **Edge cases do drain disposicionados (35.5):** a janela de
   desarme é inalcançável a verbos de porta sob o único
   `CAP_SPACE.lock()`; uma falta *do device* correndo na janela é o
   que o probe limitado + `drain_faults` existem para observar
   (`unresolved=1` no log de 35.3 — n-34-2 documentado-não-cercável);
   re-arm após um drain recusado não restaura DMA
   (`mark_queue_armed` nunca re-carimba `iommu_domain` — só um
   attach autorizado por claim o faz); um segundo claimant
   mid-drain serializa no mesmo hold.

As pernas K (32-K1..K5 + 33-K1..K3 + 34-K1 + 35-K1 — o texto de
lifecycle do roadmap, verbatim) permanecem K-pending, run-ready em
`kernel/logs/r35-k/NOTES.md`. As limitações acima continuam válidas —
a contenção real continua **hardware-gated** (`containment_confirmed`
agora reporta o veredito provado na perna VT-d emulada — DQ-35-5(a);
silício real é Phase 37) e a sandbox continua **QEMU/TCG**.

## Atualização da Phase 36 — interrupt-door completion (status; sem nova norma)

A fase 36 entregou a autorização remappable por dispositivo, **sem
alterar o corpo ratificado** de `R0_6_IOMMU_DESIGN.md` e sem nova
linha de DMA-domain (as portas 60–63 permanecem o ciclo de vida):

1. **`IrteBand` + `program_msi_irte`** (36.3, `iommu/mod.rs`): banda
   de índices do kernel acima do teto direct-mapped por sid
   (free-list top-down; `s5.1-ir` inalterado — a tabela fixa de 2048
   entradas permanece e device IRTEs authored vivem nos índices
   reservados 255/254 em TCG); `encode_irte_authored` escreve
   `SVT=ALL`/`SQ=FULL` com o sid real do BDF — um convidado que
   adivinha índice alheio falha na verificação SID (fail-closed por
   hardware); invalidação IEC por entrada com journal
   `[IOMMU][VT-d] IRTE authored bdf=… sid=… index=… vector=…`.
   `MSI_VECTOR_BASE`=152 / `MSI_VECTOR_COUNT`=16 — a banda IDT
   reservada acima de `IRQ_BASE`+`MAX_IRQ_LINE` e abaixo do cluster
   IPI.
2. **As portas** (36.3/36.4): `SYS_INTERRUPT_MSI_BIND` (linha 77 do
   contrato, A-36-2) cunha o singleton `Interrupt` por `(claim,
   index)` no slot do chamador sob o gate de autoridade do claim;
   `SYS_IRQ_ACK` em cap MSI é re-arm do binding — semântica edge, sem
   linha IOAPIC (P36-R3: nunca mensagem compat-format — `intremap=0`
   é a recusa nomeada `SYS_ERR_MSI_IR_ABSENT`, `irte_authored_count`
   permanece 0). Em TCG a sequência completa está evidenciada:
   bind → IRTE authored → `bound addr=… data=…` → `ack re-armed` →
   `dup refused` → writes authored nas caps (`MsiProgrammed`/
   `MsixMcForwarded` — a excisão DQ-33-4 levantada) → escrita real na
   tabela MSI-X via IoMem do claim → arm via `SYS_DEVICE_CFG`
   (`msix mc … readback=0x80018411`) → `doorbell` → o chão
   `pt msi observed badges=0x0`.
3. **INTx authored** (36.5, A-36-3): o registro MADT ISO alimenta
   `AuthoredIrqConfig{dest,polarity,trigger}` no dword authored do
   cap `Interrupt`; `SYS_INTERRUPT_BIND` numa linha authored programa
   a RTE authored (`rte=authored(dest=0,level=1,low=0)` no GSI-11),
   masked-on-bind preservado; TCG evidencia `[P36-ISO] overrides=5`,
   `verdict=Authored{…}` e as pernas `authored masked-*`.
4. **Entrega:** a entrega MSI/MSI-X em silício real permanece
   **K/HW-gated** — as pernas nomeadas 36-K2/36-K3
   (`kernel/logs/r36-k/NOTES.md`, forma final em 36.7). A linha
   `containment_confirmed` continua a ler prova em VT-d emulado —
   silício real é Phase 37 — e a sandbox continua **QEMU/TCG**.

## Atualização da Phase 37 — o veredicto de contenção provado em TCG (status; sem nova norma)

A fase 37 executou a perna de injeção de falta do roadmap 37.3 sobre o
backend VT-d emulado (QEMU 6.2 `intel-iommu`, TCG — sem KVM, sem
silício), **sem alterar o corpo ratificado** de `R0_6_IOMMU_DESIGN.md`
e **sem consumir nenhuma linha ABI**. O gate 5 (fault handling) da
tabela acima fica **TCG-proven end-to-end**: não basta o FRCD gravado
— a cadeia de entrega-ao-veredicto inteira executou e ficou registada
verbatim na milestone (`ptvblk` + `intremap=1`,
`tools/run-r37-2-tcg.sh`, `kernel/logs/r37-2/ptvblk-ir1/`):

- a falta forçada é driver-shaped por design (P37-R3): a fila 0 do
  dispositivo live-attached é armada no IOVA não-mapeado `0x8400000`
  (fora de toda janela mapeada *e* fora da faixa nomeada da apertura —
  falta de tradução pura) e o doorbell faz o device model DMA-ler o
  ring bogus → FRCD;
- a cadeia serial verbatim:

  ```text
  [P37-FAULT] delivered unit=0 frcd=0 sid=0x0018 did=Some(3)
        domain=2 class=Translation reason=0x0106 iova=0x8400000
  [P37-FAULT] quarantine domain=2 did=Some(3)
        containment_confirmed=true
  [P37-FAULT] domain=2 lifecycle Active -> Quarantined
        fault_count=1 containment_confirmed=true
  [P37-FAULT] drain unit=0 delivered=1 marked=0 unresolved=0
  pt fault recorded reason=262 iova=0x8400000 id=25
  pt fault quiesce refused rc=0xfffffffffffffff8
  pt fault detach=Ok
  pt fault settle quiesce refused rc=0xfffffffffffffff8
  ```

  — o registo *delivered* (DID resolve para um domínio mintado) → o
  veredito `quarantine containment_confirmed=true` → o commit
  `lifecycle Active -> Quarantined` → o stats da fronteira de porta →
  o registo tipado de `SYS_DMA_DOMAIN_GETFAULT` → a elegibilidade
  A-16-5 exercida verbatim (o quiesce é recusado tipado `…f8` sobre o
  estado terminal — `Quarantined` não é pré-estado quiesceable; o
  `detach=Ok` e o settle recusado são o caminho de reclaim do gate
  confirmado). Células de borda verbatim: a falta capless pré-attach
  drena `unresolved did=None` (o braço não severa tradução viva —
  um did resolvido re-aponta a CE presente, um did=None já está
  bloqueado — o pin zero-sever de intremap=0 segue); a re-falta no
  domínio quarantinado
  preserva a cabeça do log e `containment_confirmed` mantém-se — a
  escrita do flag é monotónica (`|=`, corrigida nesta fase: o braço
  `Quarantined` rende `(Quarantined, false)` e a escrita incondicional
  apagava um flag cometido). Sob `intremap=0` o gate §5.1 recusa o
  attach primeiro (`p37_verdict=attach_refused`) — recusa sem efeitos;
  as células `pt` correm byte-idênticas sem nenhum marcador.

**DQ-37-2 — disposição (a): GETFAULT-only (verbatim).** O braço de
notificação ao dono do §4.6 permanece **não-cabeado por design**:
`SYS_DMA_DOMAIN_GETFAULT` continua a superfície de falta nomeada do
roadmap; A-37-1 `SYS_DMA_DOMAIN_SET_NOTIFY` fica **nomeado, não
consumido** — a linha 67 (com 68–69) mantém o braço reservado
`SYS_ERR_DMA_UNSUPPORTED` verbatim e as linhas 78–79 continuam
reservadas; zero linhas ABI consumidas na fase. Em
`kernel/src/dma_domain.rs` o campo `notification: Option<u64>` é `None`
em todo o lado — a condição nunca é fixada, o braço `Some` nunca
dispara fora do pin plantado (honesto, pinado em `r37_3` e `r37_5`).

**As linhas AMD-Vi continuam o gap F-15** — DTE por dispositivo
do `attach` (`mod.rs:1946`, o `Ok(())` de bookkeeping sob DTE
bloqueada), o drain do event-log e `IntRemapEn` não existem;
`amd_vi.rs` mira o modelo `amd-iommu` de QEMU 10.x contra o 6.2
desta caixa. A campanha AMD bare-metal fica registada run-ready e
estacionada — a cláusula própria da linha do roadmap ("parked, not
skipped, and 38 proceeds on the emulated leg only") — em
`kernel/logs/r37-hw/NOTES.md` (37-HW-1..37-HW-5, onde 37-HW-3 é o
gémeo em silício desta milestone TCG com a cadeia emulada citada
verbatim como o piso a reproduzir), com o inventário K promovido em
`kernel/logs/r37-k/NOTES.md` (36-K2 = 37-HW-5).

`containment_confirmed` lê a prova no backend VT-d emulado
(DQ-35-5(a)/P37-R4 — TCG executa o re-point real da CE + o flush por
domínio); a leitura "em silício real" fica com a campanha. Os pins de
contrato do veredicto correm em host (`r37_3` ×18) e os pins
estruturais desta cauda em `r37_5`. A sandbox continua **QEMU/TCG**;
nenhum suporte de hardware, passthrough em silício ou AMD-Vi em
runtime é afirmado.

## Atualização da Phase 38 — claim IoMem chunk-granular + milestone ptgpu (status; sem nova norma)

**O que a Phase 38 adicionou** — cada linha nomeia a sua classe de
evidência: **H** = host-pin `r38_*` (`r38_1`/`r38_3`); **T** = TCG
sob o backend `intel-iommu` emulado (QEMU 6.2, grid 7/7,
determinismo 3-run); **K**/**HW** registados run-ready em
`kernel/logs/`, nunca afirmados.

| Item | Superfície | Evidência |
|---|---|---|
| Claim IoMem chunk-granular (A-38-1) | `ddenv::iomem_chunk_size_bits` ∈ {12,21,30} (4 KiB/2 MiB/1 GiB); `MAX_CLAIM_IOMEM_MINTS=192`; `MAX_DEVICE_BINDINGS` 128→256; oráculo byte-identical no per-page path | **H** (`r38_3` ×22 — 253 `size_bits` não admitidos recusados verbatim nos dois gates; 193.º mint → `ClaimError::Failed` sem efeitos; DDENV v2 `chunk_count` occupancy) + **T** (janelas por-chunk na milestone) |
| Folhas PS-bit (NPT/EPT) | `svm.rs` landed — PD-PS 2 MiB + PDPTE-PS 1 GiB (install/translate/unmap onde gpa E phys leaf-align; `InvalidGpa` tipado; piso 4 KiB intacto); `vmx.rs` gémeo compile-only | **H** (round-trips nos três níveis; vizinhos mistos nunca fundem) + **T** (gpu bar4 = 4 × 4 KiB chunks → `leaves=4` via barmirror — a pequena-janela TCG-exercitada forma; a folha-PS de 2 MiB/1 GiB é prova de pin, não de fixture TCG) |
| Probe ROM BAR (`0x30`) | `ROM_BAR_INDEX=6`; arm authored `0xFFFF_FFFE` (enable bit CLEAR — nunca 0x1); `BarAbsent`/`BarUnsized`/`BarUnaligned` tipados | **H** (ordem mask→arm→read→rom→bars→command pinada; truth-table) + **T** (`rom=0x0` verbatim — QEMU sem option ROM; e1000 lê `0xfff80000`) |
| Superfície ptgpu (milestone 38.2) | cadeia por-device ddenv→cfg shadow (`authored=0x0x98:0x0x11` MSI-X apenas; gpu `+ 5 x capid 9`; `pref=0x10` nos três, BAR4)→mirror→dma domain→attach→MSI-X→teardown→gen2 | **T** apenas — sob `intel-iommu` emulado × `intremap` 0/1 |

**A verdade da milestone, verbatim**: `attach` recusou nos três
devices sob ambos os postos intremap — `Door rc=0xfffffffffffffff8`
(`VirtioDevice entry not found`: a handoff table do broker leva só
o `vblk`@00:03.0 do boot_selftest; o kernel-side
`virtio::handoff::register_device` é o lane **38.2b em curso**).
`intremap=0` (ECAP.IR=0) recusa pre-drain `rc=…f9` com zero sever
markers. MSI-X gpu `vectors=3` bound+armed (`idx=0..2
addr=0xfee01f{d0,b0,90}`; `mc=0x80000000`/`readback=0x80028411`);
inputs `vectors=2` recusam `BandExhausted rc=0xffffffffffffffee`
(os IRQs authored 10/11 colidem com gpu/e1000 — FLAG 2). `rom=0x0`
nos três. Teardown `steps=13` por device (`D x2/I x5/R x2/F x3`);
gen-2 re-claim live (`gen=8` kbd, `gen=9` tab). **Nenhuma linha da
tabela de gates vira disposição** — `attach=Ok` nunca alcançado; os
elos dos gates 1/3/6/7 exercidos sobre a classe GPU/input ficam
registados nas justificações acima.

**As linhas AMD-Vi continuam o gap F-15** — a milestone correu no
backend VT-d emulado; DTE/event-log/`IntRemapEn` por-silício
continuam não construídos. Os registos K/HW ficam run-ready —
`kernel/logs/r38-k/NOTES.md` (38-K-1 Linux dirige
`virtio_gpu`+input+framebuffer console; 38-K-3 MSI-X em silício;
38-K-4 leaf path sob guest running) e `kernel/logs/r38-hw/NOTES.md`
(38-HW-1..4, RX 7600) — nunca afirmados. A sandbox continua
**QEMU/TCG**; nenhum suporte de hardware, passthrough em silício ou
AMD-Vi em runtime é afirmado.

## Atualização da Phase 39 — remoção do device-model + realocação da política Navi33 (status; sem nova norma)

**A Phase 39 removeu a superfície de device-model da era Phase 7**
do Ring 0 — `kernel/src/guest_control/` inteiro (16 823 linhas;
os 84 `#[cfg(test)]` do módulo retirados com ele, nunca parte do
floor), `kernel/build.rs` (o gerador do payload embutido), os
convidados smoke SVM/VMX e o plumbing `launch_*`/`handle_*` de
exit-emulation (svm.rs 4160→1604, vmx.rs 4096→1610,
hypervisor/mod.rs 152→96 — corrigido na 39-rev-corr: medido 96, o
registro dizia "97" — main.rs 1773→1716), e as features
`guest-control`/`linux-guest-debug`/`linux-guest-embedded-payload`/
`hypervisor-linux-smoke`/`hypervisor-smoke` (DQ-39-2(a),
removidas-com-a-era). O mecanismo sobreviveu per P39-R2 — contrato
vmentry/vmexit, setup VMCB/VMCS, ciclo VMXON, folhas NPT/EPT,
probe.

**A suite host foi re-baselined sem movimento silencioso** —
2536→2530 em `fc2da91` (−6 = `r05_vmexit_decode` retirado-nomeado;
três pins re-ancorados passam no lugar) → 2565→2559 pós-rebase,
cada movimento nomeado na tabela-delta de
`kernel/logs/solo-integration/r39-4-removal.cmd.txt`.

**A superfície IOMMU adjacente à descoberta de GPU saiu com a
política Navi33 (39.7, DQ-39-5(a))** — `gpu_candidates` era
subconjunto dos devices já cobertos pelo programa blocked-domain;
o que saiu foi só o consumidor da política:
`IommuProgramReport.gpu_candidates_blocked`, o token
`gpu_blocked={}` do resumo, o loop de bloqueio por-candidato, e
`log_gpu_coverage`/`coverage_for_bdf`. O programa blocked-domain
continua a cobrir cada BDF enumerado — nenhum domínio deixa de ser
programado. `covers`/`IommuCoverage`/`UnitScope::covers` ficaram
sob a porta `#[cfg(all(test, not(feature = "iommu-program")))]` do
braço `quiesce_domain_devices` — predicado legacy do harness; a
resolução de produção (`resolve_covering`/`CoveringResolution`)
está intacta. A política de candidatos vive agora fora do Ring 0
em `tools/navi33_candidates.py` (consumidor nomeado: o passo de
seleção de GPU da campanha r38-hw; ids verbatim da família
Navi33 preservados para o banco).

**Zero ABI rows; nenhuma disposição de gate vira** — a tabela de
gates fica verbatim. A evidência desta cauda é **H** (pins host
`r39_5`/`r39_7`; a contagem re-baselined) — os registos TCG da era
ficam verbatim nos logs comitted, nunca rescritos. As linhas
AMD-Vi continuam o gap F-15; as campanhas K/HW ficam run-ready —
`kernel/logs/r38-hw/NOTES.md`, `kernel/logs/r38-k/NOTES.md` —
nunca afirmadas. A sandbox continua **QEMU/TCG**; nenhum suporte
de hardware, passthrough em silício ou AMD-Vi em runtime é
afirmado.

## Atualização da Phase 40 — o freeze R0.12 da ABI/wire (status; sem nova norma)

**A Phase 40 executou o freeze R0.12 da ABI e dos wires de
fronteira-de-confiança.** `docs/ring0/ABI-FREEZE-1.0.md` é o
artefacto normativo único (DQ-40-9): o conjunto servido congela
verbatim — 74 linhas implementadas (0–66, 70, 71, 73–77),
disposições reservadas congeladas (67–69 refusal tipado
`SYS_ERR_DMA_UNSUPPORTED`; 72/78/79 `u64::MAX`; A-30-1 e A-37-1
nomeados-não-consumidos nos seus slots), e os wires
VB1/ASSIST/D3_VFS/D3_FS/D3_CON/DDENV pinados nas suas janelas.
O guarda mecânico aterrou na Phase 40.4 —
`tools/freeze_manifest.py` re-deriva a superfície para o
manifesto committed `conformance/abi-freeze-1.0.manifest.txt` e
`tools/check-abi-freeze.sh` falha qualquer deriva sem marcador de
emenda (linha nova no §13 ou ficheiro `decisions/`); o freeze é
efetivo desde o sign-off do arquiteto na Phase 40.5
(`31dd2a84` — R0.12 CLOSED).

**Zero linhas ABI consumidas esta phase; nenhuma disposição de
gate vira.** O freeze é propriedade da superfície ABI/wire —
doc+H — nunca de silício nem de mecanismo (P40-R5, DQ-40-7): a
tabela de gates fica verbatim, e as DMA rows 60–66 + o bloco
device/broker 70–77 congelam como *forma* (uma linha Provisional
congelada é um contrato estável, não um mecanismo validado).
O gap F-15 AMD-Vi continua verbatim e as campanhas K/HW ficam
run-ready — `kernel/logs/r38-k/NOTES.md`,
`kernel/logs/r38-hw/NOTES.md` — nunca afirmadas. A sandbox
continua **QEMU/TCG**; nenhum suporte de hardware, passthrough
em silício ou AMD-Vi em runtime é afirmado.
||||||| parent of 0f1edbf3 (phase39 39.8: the doc+structural half — DQ-39-9(a) re-point records appended verbatim at r37-k/r38-k END (6 moot / 11+12 re-pointed per inventory, every leg named at its surviving carrier); carries sweep — all 28 rows re-dispositioned at 39.8 + 8 phase-new rows (F-40-1-5→41.x, F-40-3-1/3→post-freeze amendment-or-fix lane, m-38-2→post-freeze DDENV-schema corrective, FINDING-39-6-1/2 closed 0fb6ee8, m-38-1 record-only); phase-close tails (RING0_ROADMAP close-out naming 39-rev + IOMMU/HYPERVISOR_STATE tails + TRACK-U discharge note); r39_8 x7 structural pins; r28-svc TCG evidence (attributed ARMED lines on the scripted leg); ledger row at END; sidecar r39-8-dispositions.cmd.txt)

## Fecho da Phase 39 (PLAN-PHASE39 39.8 — apenas texto de status)

- **Todas as linhas substantivas aterrissadas; o gate de saída é o
  39-rev.** Cada linha do ledger do `PLAN-PHASE39.md` marca `done`;
  o carry nomeado da fase (`IPC_TIMEOUT_ARMED`) descarregou em
  `1b09b7e1` — a linha armed emite uma vez por door na fronteira do
  próprio IPC door, com `door=`/`ep=`/`domain=<vspace-root>`
  verbatim (a etiqueta named-honest; o NOME do domínio vive no proc
  table do init — R-U-6); `is_address_in_usable_ram` ganhou
  `checked_add` na mesma commit.
- **As pernas K órfãs re-apontadas** — as tabelas DQ-39-9(a)
  aterrissaram verbatim no fim de `kernel/logs/r37-k/NOTES.md` +
  `kernel/logs/r38-k/NOTES.md` (31-K1..6 fechadas-como-moot;
  32-K1..5 carrier-trocado para o bloco de lançamento da phase-39;
  33-K1..3/34-K1/35-K1/36-K1/38-K-1 sujeito-re-formado na imagem
  Buildroot/`tools/linux-guest` sobre o carrier 38-K-2; todas as
  pernas de mecanismo/silício inalteradas). Nenhuma perna aponta
  silenciosamente para maquinaria apagada.
- **O sweep de carries re-disposicionou tudo** — F-22-1 fechado no
  seu dono nomeado (40.2, ratified-as-is); F-40-1-5 → o follow-up
  41.x nomeado; F-40-3-1/3 → a faixa amendment-or-fix pós-freeze;
  m-38-2 → uma faixa corretiva de esquema DDENV pós-freeze
  (classe-amendment); o HOLD da auditoria externa fica verbatim no
  39-rev. Zero ABI rows; a contagem da suite re-baselined — o
  registo final é o ledger + o sidecar da lane.
- As linhas AMD-Vi continuam o gap F-15; as campanhas K/HW ficam
  run-ready — nunca afirmadas. A sandbox continua **QEMU/TCG**;
  nenhum suporte de hardware, passthrough em silício ou AMD-Vi em
  runtime é afirmado.

## Atualização da Phase 41 — a matriz multiplataforma publicada (status; sem nova norma)

A Phase 41 publicou `docs/ring0/R0_13_PLATFORM_MATRIX.md` — a
matriz de fidelidade de mecanismo pós-remoção (o row set do censo
41.1 × as cinco colunas {TCG-SVM, KVM-AMD, KVM-Intel, HW-AMD,
HW-Intel}; toda célula evidenciada ou nomeada `not run — gated on
X` verbatim). Os "host-gated opens" acima (:105–107) ficam
re-nomeados contra a matriz — nunca afirmados:

- **Open 1 (KVM/multi-AP PI donation/ordering)** — verbatim,
  inalterado: permanece host-gated fora da matriz de mecanismo.
- **Open 2 (I.3B multi-AP KVM matrix)** — a re-tentativa foi
  nomeada em ambos os vendors em 41.4 (I.3B-AMD + KI-7,
  roadmap-41.4 verbatim) — K-parked; o **HOLD permanece HOLD**
  até a evidência aterrissar, nunca promovido pela existência da
  re-tentativa.
- **Open 3 (real `vmlaunch`/`vmrun`, INVEPT/SVM ASID flush,
  cross-CPU `vmclear`, multi-AP §9 teardown)** — agora
  column-named: `vmrun` real = K-2/A-29-1 na coluna KVM-AMD;
  `vmlaunch` real = KI-1/KI-6 na coluna KVM-Intel; INVEPT =
  ausência nomeada (PG-41-1-11 — nenhuma instrução/campo VMCS);
  SVM ASID flush = o write `TLB_CONTROL` entry-side, gated em
  nrip-save no TCG; cross-CPU `vmclear` = a perna authored KI-4
  (R0_5 §9.6 `last_cpu` + o doorbell); multi-AP §9 teardown =
  I.3B-AMD/KI-7. Tudo `not run — gated` verbatim.
- **Open 4 (AMD-Vi hardware)** — verbatim, inalterado: o gap
  F-15 permanece (sem DTE per-device / event log / `IntRemapEn`).
- **Open 5 (F-15-2/F-15-12)** — verbatim, inalterado.

A postura §5.1 ficou honrada sob o grid vivo: as células `ir0` do
r41-3 carregam a recusa IRTE verbatim e as `ir1` o IRTE authored
(seis células, marker chains em ordem). As pernas MSI/IRTE
authored em silício ficam column-named (36-K3 → HWI-2;
36-K2/38-K-3 → as colunas HW). As Tier rows em
`HARDWARE_SUPPORT_POLICY` foram escritas só a partir da matriz —
nenhuma linha Tier 1 existe. A sandbox continua **QEMU/TCG**;
nenhum suporte de hardware, passthrough em silício ou AMD-Vi em
runtime é afirmado.
