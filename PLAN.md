# PLAN.md — Hardening VeridianOS — Agente B

## 1. Cabeçalho

- **Data de início:** 2026-09-01
- **Agente:** B — Subsistemas + Integração
- **Worktree:** `C:\Users\leo1l\veridian-hardening-B-wt`
- **Branch:** `hardening-B` (a partir de `phase5-reconciled`)
- **Base commit:** `09b9c914e08496c3efd773bd0519f7246d955074`
- **Ficheiro de registo:** `kernel/docs/hardening/FINDINGS-B.md` (append-only)

## 2. Objetivo

Realizar hardening focado nos subsistemas do kernel e na integração de componentes, com prioridade absoluta para segurança, memory-safety, isolamento IOMMU, capabilities e controlo de guest, seguindo metodologia iterativa obrigatória (Fases 1 a 5) e as regras de higiene R-H1 a R-H10.

## 3. Prioridades

1. **CRÍTICOS**
   - Segurança e memory-safety (ponteiros, `unsafe`, validação de buffers).
   - IOMMU — mapeamentos, invalidação, proteção contra DMA.
   - Capabilities — criação, delegação, revogação, verificação.
   - Syscalls — validação de argumentos, limites, robustez.
2. **IMPORTANTES**
   - Lógica de controlo de objetos e componentes.
   - Dívida técnica e consistência entre crates.
3. **NORMAL**
   - Documentação, testes, refactoring controlado, otimização de performance.

## 4. Módulos no Escopo e Ordem de Ataque

### Ordem por prioridade

1. `kernel/src/iommu/` — DMA, mapeamentos, invalidação (CRÍTICO)
2. `kernel/src/syscall/` — superfície de ataque do kernel (CRÍTICO)
3. `kernel/src/object/` — capabilities e estado de objetos (CRÍTICO)
4. `kernel/src/component/` — composição e confiança de componentes (CRÍTICO)
5. `kernel/src/virtio/` — dispositivos virtuais, buffers e validação (IMPORTANTE)
6. `kernel/src/platform/` — abstrações de hardware, portabilidade (IMPORTANTE)
7. `kernel/src/guest_control/` — isolamento de guests (IMPORTANTE)
8. `crates/` — bibliotecas partilhadas, invariants (IMPORTANTE)
9. `kernel/tests/` — validação do hardening (NORMAL)
10. `tools/` — scripts e utilitários de apoio (NORMAL)

## 5. Ciclo Iterativo por Módulo

Para cada módulo, executar as 5 fases de forma operacional:

### FASE 1 — VÊ
- Listar ficheiros do módulo.
- Identificar funções `unsafe`, FFI, pontos de entrada de syscalls, handlers de interrupção e operações IOMMU.
- Anotar dependências externas e trusts.
- Produzir notas iniciais em `FINDINGS-B.md` (apenas observações, sem conclusões).

### FASE 2 — VERIFICA
- Revisar manualmente invariantes de memory-safety.
- Verificar limites de buffers, tamanhos de arrays, alinhamento.
- Confirmar validação de capabilities e permissões.
- Verificar concorrência e secção crítica.
- Classificar cada finding em severidade e categoria.

### FASE 3 — CORRIGE
- Aplicar a menor correção possível no ficheiro do módulo em escopo.
- Nunca modificar ficheiros fora do escopo definido.
- Garantir que cada correção respeita R-H1 a R-H10.
- Documentar a correção no registo `FINDINGS-B.md`.

### FASE 4 — REVERIFICA
- Re-ler o ficheiro corrigido.
- Verificar que o invariante anterior foi resolvido sem introduzir regressões.
- Confirmar que não há novos avisos de compilação relevantes.
- Atualizar o estado do finding no registo.

### FASE 5 — REPORTA
- Atualizar `kernel/docs/hardening/FINDINGS-B.md` com o finding e a ação tomada.
- Reportar imediatamente ao arquiteto se:
  - O finding for CRÍTICO;
  - O contador de findings desde o último report atingir 10;
  - Existir um bloqueio técnico.
- Sinalizar findings imprescindíveis para a Phase 6 na secção respetiva.

## 6. Critérios de Severidade e Categoria

### Severidade

- **CRÍTICO:** Vulnerabilidade que permite escape de sandbox, corrupção de memória do kernel, execução arbitrária, ou falha de isolamento IOMMU/guest.
- **ALTO:** Falha de validação que pode levar a panic, leak de informação ou negação de serviço.
- **MÉDIO:** Lógica incorreta, inconsistência, dívida técnica ou falta de defesa em profundidade.
- **BAIXO:** Melhoria de clareza, documentação, testes, refactoring ou performance.

### Categoria

- `memory-safety`
- `iommu`
- `capability`
- `syscall`
- `virtio`
- `platform`
- `component`
- `guest-control`
- `logic`
- `debt`
- `docs`
- `tests`
- `refactor`
- `performance`

## 7. Formato do Registo `kernel/docs/hardening/FINDINGS-B.md`

O ficheiro é **append-only**. Nunca apagar linhas; apenas adicionar novos registos e atualizar estados.

### Secções obrigatórias

1. **Cabeçalho do registo:**
   - Data, módulo, fase, agente.
2. **Tabela/lista de findings:**
   - ID (e.g., `B-001`)
   - Ficheiro e linha
   - Categoria
   - Severidade
   - Descrição sucinta
   - Fase detetada (1-5)
   - Estado (`aberto`, `em-correção`, `corrigido`, `reverificado`, `reportado`, `bloqueio`)
   - Notas para Phase 6 (`sim`/`não`)
3. **Secção de imprescindíveis para Phase 6:**
   - Lista de findings marcados como `imprescindível: sim`.
   - Deve ser mantida atualizada no final de cada fase de report.

## 8. Primeiro Módulo a Atacar

**Módulo:** `kernel/src/iommu/`

### Razão
- O IOMMU é a barreira de isolamento DMA; falhas aqui são CRÍTICAS e podem comprometer todo o sistema.

### Primeiras Ações Concretas (Fase 1 — VÊ)

1. Listar todos os ficheiros em `kernel/src/iommu/`.
2. Identificar funções de mapeamento, invalidação de TLB/Context e handlers de fault.
3. Procurar usos de `unsafe`, ponteiros de hardware e buffers de dispositivo.
4. Mapear dependências para `kernel/src/virtio/` e `kernel/src/platform/`.
5. Iniciar o registo em `kernel/docs/hardening/FINDINGS-B.md` com as observações iniciais.

## 9. Regras de Higiene em Vigor

- R-H1 a R-H10 aplicam-se a todo o trabalho. Resumidamente:
  - Alterações mínimas e focadas.
  - Sem modificações fora do escopo.
  - Append-only no `FINDINGS-B.md`.
  - Report imediato em findings críticos, a cada 10 findings e em bloqueios.
  - Commits por passo, mensagens claras, sem código não pedido.
  - Manter o grafo de conhecimento atualizado quando aplicável (`graphify update .` após alterações de código).

## 10. Notas Operacionais

- Antes de modificar qualquer código, confirmar que o `PLAN.md` foi revisto e aprovado.
- Nunca escrever código fora dos módulos listados no escopo.
- Após cada módulo, atualizar a secção de imprescindíveis para Phase 6.
