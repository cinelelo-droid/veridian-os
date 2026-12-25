# orch5-stdout — saída dos programas na consola (25/12/2026)

## Resultado: a premissa da tarefa não se confirma
A tarefa partia de "no perfil por omissão, o que um programa imprime fica no anel do kernel e nunca chega ao
utilizador". **Não é assim nesta árvore.** Desde `419d9e498e` (F-E2E-SH-2) o braço `SYS_PRINT` chama
`serial::print_domain`, que escreve sempre na COM1; só os prints do próprio kernel (`serial_println!`) vão para o
anel quando a COM1 está reclamada. A consola não tem outra saída além da COM1, logo é o mesmo fio.

Origem do engano: `2026-12-25-orch5-time.md` (Limites) afirma-o, mas o `--time-probe` corre sempre com
`uart-claim-mirror`; o perfil por omissão não foi observado. O smoke por omissão da própria lane
(`time-runs/boot-smoke-20261225-130940`) já mostra `[BYE]`/`[HELLO]` depois de `[uart] claimed`.

Por isso o anel pm/shell, a op nova e a emenda de ABI **não foram construídos**: não há defeito de visibilidade para
corrigir, e custariam uma op de contrato, páginas partilhadas com código não confiável e uma política de perda que
hoje não existe (`SYS_PRINT` é síncrono). A decisão de os querer por outras razões é do arquitecto (ver abaixo).

## O que foi acrescentado
- `user/flood` (`run flood N [crash|park]`): fonte de saída para testes; membro novo do manifesto.
- `tools/check-boot-smoke.sh --stdout-probe` (opt-in): usa as features pedidas, sem acrescentar nenhuma.

## Evidência (BOOTED, TCG-local, `-smp 1`, base 2a66dde079 + estes ficheiros)
`tools/with-qemu-slot.sh 4 tools/check-boot-smoke.sh --stdout-probe --keep` — features do kernel
`r02b-i1-logical-topology,pci-program,iommu-program-confirm`, `mode=claimed`:

| Verificação | Resultado |
|---|---|
| `run date` | `Fri Dec 25 13:23:46 UTC 2026` antes de `wait pid=10 exited code=0` |
| `run flood 400` | 400 linhas de 64 B (25 600 B), completas e em ordem, antes do `wait` |
| `run flood 40 crash` | 40 linhas + `last-bytes crash`, depois `faulted` |
| `run flood 40 park` + ^C | 40 linhas + `last-bytes park`, depois `killed pid=` |
| `flood 3` e `bye 7` seguidos na banda 0 | sem bytes do primeiro no segundo |

Logs: `/home/user/stdout-runs/boot-smoke-20261225-131805/serial.log` (tabela; árvore suja, só com estes ficheiros) e
`/home/user/stdout-runs/boot-smoke-20261225-132744/serial.log` (repetição, mesma imagem, árvore limpa `c1f6cfb60a`): PASS nas duas.
Smoke por omissão com a mesma imagem: PASS (`/home/user/stdout-runs/default1.out`).

## O que continua mal (observado ou lido no código)
1. **Registos de serviços misturados**: 53 linhas `[registry]`/`[SPAWN]`/`[loader]`/`[SHELL]` à volta da saída nesta
   sonda. São `SYS_PRINT` de serviços, não do kernel. "Nenhum log na consola" **não** está cumprido; o
   `serial-attach.py` filtra-os só no terminal do anfitrião. A sonda remove-as antes de comparar e conta-as.
2. **Intercalação com a shell**: o filho corre logo após o spawn; `spawned ... state=live` pode cair a meio de uma linha
   sua (observado: `[BYE] registry blk=spawned bye pid=15 state=live`).
3. Sem captura: `run a > ficheiro` e `a | b` não são possíveis com `SYS_PRINT`.
4. Os bytes não são filtrados: um programa pode enviar sequências de controlo ou imitar linhas da shell (leitura do
   código, não testado).

O ponto 1 resolve-se a encaminhar/calar os prints dos serviços, não com um anel para programas. Os pontos 3 e 4 (e o 2,
se a shell passar a escrever tudo) são o argumento real para o anel.

## Limites
SMP, KVM e perfil com ecrã não testados. Sonda não exercitada contra um kernel que retenha a saída. Suíte r01a não
corrida. `check-abi-freeze.sh`: nenhuma superfície alterada; a única falha é `parent commit absent @92e985dd4c` (história rasa).
