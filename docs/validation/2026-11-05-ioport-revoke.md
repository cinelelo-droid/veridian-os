# SEC-01 / F-GC-2 — atualização do IOPB da thread ativa

Data: 05/11/2026. Destino: `solo-integration`, em stack sobre o PR #903.
Base: `9d5f56b1188be7de904ebeff54dd899ccd5cf72b`.
Correção: `168011c8825a11b00f6c955c84933fbef956cb2a`.
Ramo: `hoplite/lepreon-d295756e--boot-ownership--io-revoke`.
Estado: **prova local concluída; fecho condicionado à validação SMP**.

## Defeito e alteração

O revoke atualizava `Tcb.allowed_io_ranges`, mas o bitmap I/O da TSS só era
reconstruído numa troca de contexto. A thread que continuasse a executar
podia manter a permissão de hardware. O mesmo problema existe nas refs
Native Alpha `be9d07cb693ccc5a4baa11d00f6313b115d3d305` e Wave 1
`c1c46da607a1bdfb5a3d015860be15412c201089`; não foi localizada uma correção
integrada para reutilizar.

- O snapshot de threads inclui geração e identidade/CDT da raiz CSpace;
  a fase de escrita revalida esses valores e nega ranges se a raiz mudou.
- Após o revoke, cada CPU com TCB ativo afetado reconstrói a própria TSS.
  No CPU local isso acontece imediatamente; o pedido remoto usa o IPI de
  preempção existente e é servido antes de `yield_now` escolher continuar
  na mesma thread ou trocar de contexto.
- O ACK é publicado com Release depois da atualização; o revoker espera
  com Acquire antes de devolver sucesso. A escrita da TSS não é remota.
- O sender dedicado limita as esperas pelo ICR e o percurso limita a espera
  por ACK. São limites de iterações, não uma promessa de latência em tempo
  real. Erro de envio/ACK depois de remover autoridade interrompe o revoke
  por panic, sem devolver sucesso. Isso não é prova de fail-stop global.
- Enable/revoke usam um guard com `try_lock`: concorrentes devolvem erro
  em vez de esperar pelo guard com IRQs desativadas. A varredura mantém
  separadas as fases THREADS, CAP_SPACE e THREADS.
- Os senders gerais de IPI e o layout/ABI não mudam.

A revisão independente não encontrou outro defeito confirmado neste
percurso de sincronização. Identificou uma lacuna **preexistente**, mantida
fora do âmbito: mover uma capability IoPort com `SYS_CNODE_MOVE` não força
refresh do antigo titular. Esta correção garante o percurso de revoke
explícito; não certifica que todo move/delete equivale a revogação imediata.

## Gates efetivamente executados

Rust `nightly-2026-09-02`; QEMU `1:8.2.2+ds-0ubuntu1.18`; OVMF
`2024.02-2ubuntu0.10`; backend **TCG**.

| Gate | Resultado |
|---|---|
| Host `r01a-host`, âmbito desta correção | 947 passaram; 19 ignorados; doctests: 19 passaram e 1 ignorado |
| Regressões de bitmap, produção `TaskStateSegment` | 2 passaram: limpa permissão revogada, preserva grant restante, nega tudo sem grants |
| Build kernel `bringup-self-tests` | Passou |
| Build kernel `bringup-self-tests,r02b-i3ar2-linearizable` | Passou |
| QEMU q35, 1 vCPU, 512 MiB, sem initrd | T8b e provas diferidas passaram; chegou ao scheduler |
| QEMU q35, 4 vCPUs, mesmo RAM, perfil I.3A-R2 | T8b local passou, mas bootstrap ficou BSP-only; **não prova atualização remota** |

O T8b executa o helper de revoke usado pela syscall no TCB atual, inspeciona
o bitmap da TSS instalada e verifica que um port foi negado, dois grants
permaneceram ativos e o contador de context switches não mudou. Não executa
um `in`/`out` Ring 3 com verificação de #GP. O fixture escolhe slots CNode
realmente vazios; a primeira execução descobriu slots bootstrap ocupados,
e esse erro foi corrigido sem remover a asserção de exclusividade.

As repetições finais usam fontes do commit da correção, sem diferenças em
`kernel/src`, `shared` ou `bootloader`; alterações independentes de loader
ainda estavam locais e não entram nesses binários. Logs e metadados:
[`evidence/2026-11-05-ioport-revoke/`](evidence/2026-11-05-ioport-revoke/).
Cada VM sem initrd foi encerrada por `timeout --foreground 25s`, exit 124,
depois dos marcadores. Isso não é prova de shell ou soak.

```sh
repo="$(pwd)"
(cd /tmp && RUST_MIN_STACK=16777216 cargo test \
  --manifest-path "$repo/kernel/tests/r01a-host/Cargo.toml" -- --test-threads=1)
cargo build -p veridian-kernel --target x86_64-unknown-none \
  --features bringup-self-tests
cargo build -p veridian-kernel --target x86_64-unknown-none \
  --features bringup-self-tests,r02b-i3ar2-linearizable
```

Converter cada ELF com `llvm-objcopy -O binary` e usar a ESP/QEMU descritos
no [gate de ownership](2026-11-05-kernel-window.md), com 512 MiB e `-smp 1`
ou `-smp 4`, respetivamente.

## Prova em falta

No perfil de 4 vCPUs, `selected_mask=0xf`, mas `online_mask=ready_mask=0x1`.
O log mostra `HPET prerequisite rejected reason=hpet-disabled` e
`calibration rejected reason=MissingInvariantTsc`; o protocolo recusa iniciar
APs antes de INIT. Não foi contornado esse guard nem forjada estabilidade do
clock para obter uma aparente prova SMP.

Falta executar revoke com titular ativo remoto, migração/TCB reuse durante a
varredura, revalidação concorrente e falta de ACK/ICR, num perfil com SMP
efetivamente admitido. KVM/hardware também não foram executados. O item
permanece aberto/condicionado, sem declarar isolamento SMP certificado.

## Rebase sobre a baseline integrada (18/11/2026)

O PR #904 ficou `CONFLICTING` após os merges de #901/#902/#903 na baseline
`solo-integration`. O ramo foi rebased sobre
`83a204d993316b330289aea43f24d5fcf5a89807` (e avanços posteriores). O único
conflito foi em `kernel/tests/r01a-host/src/lib.rs`, resolvido mantendo os
módulos de grants do init e acrescentando `ioport_revoke_tests`. O commit de
correção passou a
`168011c8825a11b00f6c955c84933fbef956cb2a`.

Gates re-executados no checkout rebased (sem QEMU disponível no ambiente):

- `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml
  --no-fail-fast -- --test-threads=1` (executado fora da raiz do repo, para
  não herdar o `build-std` de `.cargo/config.toml`):
  **950 passed, 0 failed, 19 ignored**, incluídos
  `ioport_revoke_tests::revocation_refresh_blocks_every_port_when_no_grant_remains`
  e
  `ioport_revoke_tests::revocation_refresh_clears_stale_bitmap_bits_and_keeps_remaining_grants`;
  mais **19 doctests passed**.
- `cargo build -p veridian-kernel --target x86_64-unknown-none --features
  bringup-self-tests`: **Finished**, sem erros (apenas warnings preexistentes).
- `cargo build -p veridian-kernel --target x86_64-unknown-none --features
  bringup-self-tests,r02b-i3ar2-linearizable`: **Finished**.

Os gates QEMU/TCG originais não foram re-executados neste ambiente; a sua
evidência de 05/11/2026 acima permanece válida para o código pré-rebase, cujo
delta funcional se limita à resolução do módulo de testes. A prova SMP em
falta permanece exatamente como descrito na secção anterior.
