# VAL-01 — Targets privados e proveniência dos binários

Recorte de VAL-01 em `fix/val01-build-provenance`, baseado em
`9b796a25d43b0c065a85bf4a9817cf1dbc65ffe0`, com destino a `solo-integration`.
A campanha passou em `308d11735dd081103a4399949cab923815e4ab1d`. Integração
pendente. A alteração afeta quatro ficheiros de tooling; o código do OS,
contratos de boot e ABI de syscalls mantêm-se.

## Problema e solução

A entrega local F-GC-2 encontrou uma falha real: um cache Cargo partilhado entre
worktrees devolveu o ELF do witness anterior, embora os pins de fonte descrevessem
a correção. A validação nativa detetou o erro. O runner aceitava diretamente o
diretório recebido em `--target-dir` e copiava executáveis dos caminhos habituais
desse cache, sem validar a sua origem.

O [módulo de builds](../../tools/baseline_build.py) cria agora, de forma exclusiva,
um subdiretório `baseline-*` vazio, com modo 0700. O marcador de propriedade fixa
checkout, toolchain e digest canónico do inventário de fontes declarado. O
recibo conserva uma cópia e SHA desse marcador; os builds e o staging verificam
a sua integridade. Cada campanha recebe um diretório diferente, mesmo quando
usa o mesmo pai ou checkout.

Os builds emitem JSON do Cargo. O validador exige um evento de binário primário,
um `build-finished` com sucesso, `fresh=false`, manifesto e fonte primária no
checkout esperado, features pedidas e o executável exato no target privado.
Dependências já compiladas dentro da mesma campanha podem ser reutilizadas.
Eventos ausentes, duplicados, de outro checkout ou de primários cached são
recusados.

O output é copiado imediatamente para um snapshot exclusivo e o seu SHA fica
ligado ao evento Cargo e ao digest dos inputs. Os seis perfis do kernel têm
snapshots separados; bootloader e init também. O staging copia EFI/init dos
snapshots verificados e passa o ELF de componentes verificado ao objcopy.
O recibo liga os três membros da imagem aos seus builds e à transformação.
Hashes, logs, snapshots e ligações são verificados antes e depois do TCG.

## Evidência executada

| Controlo | Resultado |
|---|---|
| Antes | witness do construtor falhou: o target partilhado era aceite diretamente |
| Testes do runner | 27 passaram; 19 são novos |
| Recusas unitárias | manifesto/fonte/output estrangeiros, primário cached, evento incompleto/duplicado, feature ausente, owner ou inputs alterados, snapshot/log alterados, staging de outro binário e objcopy sem o snapshot esperado |
| Dois worktrees reais | no target partilhado, B devolveu A com `fresh=true` e o mesmo SHA de A |
| Targets privados | A devolveu A; B devolveu B; ambos com primários `fresh=false` |
| Recusas com Cargo real | repetição de B em cache e evento B apresentado como build A foram recusados |
| Recusas CLI | imagem legada sem proveniência e campanha com guest já executado recusadas antes de staging/novo guest |
| Host do OS | 981 passaram; 19 ignorados anteriores mantidos |
| Documentação host | 19 passaram; um exemplo ignorado mantido |
| Componentes | 271 testes de biblioteca e 453 de integração passaram |
| Verificadores de logs | I.LC 15; I.3A-F 14; R2 16 passaram |
| Builds reais | seis perfis de kernel, bootloader e init; oito primários compilados com proveniência validada |
| TCG | três arranques A3 com conservação de frames/registos |

A prova de cache usa dois worktrees Git reais de uma pequena aplicação Rust,
com fontes diferentes de igual comprimento e mtime de B anterior ao build A.
As operações Cargo são offline e locked. O teste também regista o comportamento
legado se uma versão futura do Cargo já não reproduzir o erro; a aprovação
continua a exigir os outputs corretos nos targets privados e ambas as recusas.
Inputs, comandos, eventos JSON, stdout observado, owners e snapshots ficam
conservados. A prova faz parte da campanha normal do runner.

Os seis ELFs de kernel são byte a byte idênticos aos da entrega local F-GC-2.
As verificações da janela física de 64 MiB e da TSS local sem context switch
continuam a passar nos três logs. O ficheiro de kernel existente no cache pai
também conservou o seu SHA. Os 18 testes C-12 substituídos por C-13 e a baseline
de panic intencional continuam ignorados, com os mesmos nomes.

## Compatibilidade e custos

`--target-dir` passa a indicar o **pai dos targets privados**, não o diretório
de outputs Cargo da campanha. O caminho efetivo fica em `build_cache.directory`
no recibo e em `CARGO_TARGET_DIR` nos registos dos passos. Usar a imagem em
`<output>/esp`; um executável que já exista diretamente no pai pode pertencer
a outra campanha.

A política evita o cache de compilação de campanhas anteriores e acrescenta
tempo de build e espaço por execução. Os diretórios anteriores são preservados
para inspeção; a ferramenta não os apaga. Os snapshots permitem reverificar
a entrega sem depender da presença do cache vivo.

`--image-from` exige agora uma campanha primária com esta proveniência, snapshots
e imagem íntegros, inputs compatíveis e gates definidos pelo mesmo contrato.
Recibos históricos continuam a descrever as suas execuções, mas não satisfazem
este contrato de reutilização. A regra existente de reutilização apenas após
falha anterior ao guest mantém-se; esta entrega ensaiou explicitamente as
recusas de recibo legado e de campanha que já executou o guest.

A proveniência protege contra erros de workflow/cache com Cargo e compilador
confiados. O inventário de inputs é o declarado em SOURCE_PATHS; o ambiente,
toolchain e dependências externas não constituem aqui um build hermético ou
uma cadeia de atestação criptográfica. Permissões do diretório não isolam
processos hostis do mesmo utilizador. Reprodutibilidade byte a byte dos
metadados PE, CI, outras linhas de integração, KVM/hardware e os bloqueios
RUN-01/SEC-01 continuam fora do fecho desta frente.

## Reproduzir

Num checkout limpo com os requisitos BASE-01, escolher um output novo. O pai
de targets pode já conter outras campanhas:

```bash
. "$HOME/.cargo/env"
LD_LIBRARY_PATH=/workspace/scratch/u41-qemu/usr/lib/x86_64-linux-gnu \
python3 -B tools/check-integration-baseline.py \
  --output /workspace/scratch/val01-build-provenance/reproduce \
  --target-dir /workspace/scratch/val01-targets \
  --qemu /workspace/scratch/u41-qemu/usr/bin/qemu-system-x86_64 \
  --qemu-data-dir /workspace/scratch/u41-qemu/roms \
  --ovmf-code /workspace/scratch/u41-qemu/usr/share/OVMF/OVMF_CODE_4M.fd \
  --ovmf-vars /workspace/scratch/u41-qemu/usr/share/OVMF/OVMF_VARS_4M.fd
```

Para executar só as verificações do runner e a prova real de cache:

```bash
python3 -B tools/tests/test_integration_baseline.py
python3 -B tools/tests/probe_build_isolation.py \
  --output /workspace/scratch/val01-build-provenance/reproduce-probe
```

A campanha efetiva usou o pai `/workspace/scratch/boot02-target`, que já tinha
artefactos de outro worktree, e criou o seu próprio subdiretório. O
[manifesto](../../kernel/logs/solo-integration/val01-build-provenance/manifest.json)
fixa fontes, owner, eventos, logs, snapshots e imagem. Num commit de entrega
limpo, executar
`python3 -B kernel/logs/solo-integration/val01-build-provenance/verify.py` para
reverificar os artefactos sem recompilar nem precisar do target vivo. O recibo
de entrega fica em `/workspace/scratch/val01-build-provenance/delivery-receipt.json`.
