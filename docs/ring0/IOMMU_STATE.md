# IOMMU state
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Fixar o limite atual de AMD-Vi, VT-d e DMA comum antes de qualquer passthrough.

## Estado e âmbito

**Experimental.** O chain iommu → iommu-smoke → iommu-program → iommu-program-confirm está em kernel/Cargo.toml:13-17. A auditoria compilou os gates, mas não executou programação ativa.

## AMD-Vi

IVRS/IVHD/IVMD são parseados em kernel/src/acpi/ivrs.rs:69-245. Discovery prepara device table, command buffer e event log em iommu/amd_vi.rs:12-50. Mesmo no caminho program, program_blocked_unit declara enable skipped: not yet safe em amd_vi.rs:54-73.

Estado: parsing Implemented; descoberta Partially implemented; tradução/map-unmap/interrupt remapping/passthrough Missing.

## Intel VT-d

DMAR, DRHD e RMRR são parseados em kernel/src/acpi/dmar.rs:63-267. Discovery prepara root/context tables em iommu/intel_vtd.rs:59-95. O caminho confirmado escreve RTADDR, invalida context/IOTLB e pede TE em intel_vtd.rs:147-175; sem confirmação, termina dry-run na linha 148.

Estado: parsing/preparação Partially implemented; programação hardware Experimental; hardware proof Unknown.

## Camada comum

IommuManager cria domínio bloqueado e assignments em iommu/mod.rs:221-249. Porém map_iova e unmap_iova devolvem UnsupportedMapping em 251-285 e flush_iotlb é stub em 287-289. smoke é read-only em 525-558.

## Gates antes de tradução/passthrough

1. ownership exclusivo;
2. domain lifecycle;
3. map/unmap;
4. IOTLB invalidation;
5. fault handling;
6. interrupt remapping;
7. reset/quarantine;
8. recovery;
9. hardware test controlado.

> GPU passthrough não pode começar antes destes gates.

## Limitações, decisões pendentes e atualização

Não existem capabilities DMA/MMIO, ownership de device ou recovery. Atualizar antes de habilitar TE, atribuir device ou expor DMA a Ring 3.
