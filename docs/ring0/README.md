# VeridianOS Ring 0 — índice R0.0
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Esta diretoria fixa o baseline documental do Ring 0: o que o kernel faz no checkout auditado, os limites conhecidos e os contratos necessários antes de aumentar o TCB.

## Estado e âmbito

Baseline: `master` em `3ae589a72a9840afc1d9a826518db761cafd1cb3`. Estes documentos descrevem o código, features, scripts e logs existentes nesse checkout; não constituem prova de hardware não reproduzida.

Estados de evidência: **Implemented**, **Partially implemented**, **Experimental**, **Scaffold**, **Missing**, **Unknown** e **Historical evidence only**. “Implemented” significa código alcançável, não afirmação de maturidade ou prontidão operacional.

## Leitura recomendada

| Documento | Responsabilidade | Quando atualizar |
| --- | --- | --- |
| `RING0_CHARTER.md` | Limites constitucionais do TCB | Mudança de fronteira Ring 0/Ring 3 |
| `RING0_SCOPE.md` | Posicionamento de cada subsistema | Módulo privilegiado novo ou migração |
| `THREAT_MODEL.md` | Assets, adversários e trust boundaries | Nova autoridade, device ou ABI |
| `KERNEL_INVARIANTS.md` | Contratos verificáveis | Alteração de capability, IPC, MM ou SMP |
| `R0_1F_THREAD_LIFETIME_CONTRACT.md` | Estados, pontos de linearização, locks e quiescência de TCB/VSpace | Alteração de switch, wake, migração, reply ou teardown |
| `HARDWARE_SUPPORT_POLICY.md` | Perfis e tiers de hardware | Novo resultado de hardware real |
| `UNSAFE_INVENTORY.md` | Clusters unsafe e método de auditoria | Novo unsafe ou asm/MMIO |
| `HYPERVISOR_STATE.md` | Estado separado VMX/SVM | Run de VM ou feature backend |
| `IOMMU_STATE.md` | Limites AMD-Vi/VT-d/DMA | Programação ou mapa DMA |
| `ABI_POLICY.md` | Princípios ABI Ring 0/Ring 3 | Novo objeto ou syscall pública |
| `RING0_COMPONENT_INVENTORY.md` | Inventário e classes A–F | Alteração de reachability |
| `RING0_ROADMAP.md` | Gates e tracks R0.x | Conclusão ou bloqueio de fase |

## Evidência, limitações e decisões pendentes

Referências locais usam `caminho:linha` e símbolo: `kernel/src/main.rs:297` para smoke hypervisor e `kernel/src/arch/x86_64/svm.rs:1523` para Linux SVM. Logs são históricos salvo indicação contrária. ABI VM/vCPU, ownership de devices e lifecycle DMA ainda não estão adotados.

## Critérios de atualização

Após qualquer alteração privilegiada, atualizar inventário, invariantes e documento do subsistema. Runs de hardware atualizam a matriz respetiva. Não transformar intenção em evidência.
