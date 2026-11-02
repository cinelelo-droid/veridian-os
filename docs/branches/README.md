# Guia dos branches do VeridianOS

Atualizado em **31/10/2026**. O repositório ficou com **199 ramos mantidos** e **1646 ramos históricos preservados em tags anotadas**. Os 62 PRs abertos mantiveram os ramos de origem e de destino.

**Suplemento de 02/11/2026:** o [handoff da cadeia solo](solo-handoff.md)
mapeia oito entregas cumulativas recentes, com dependências, SHAs e gates.
As contagens e tabelas do catálogo de 31/10 continuam a ser históricas; o
suplemento não as apresenta como uma recontagem global atual.

## Onde encontrar o trabalho

- [Ramos mantidos, por finalidade](active.md).
- [PRs abertos e dependências entre branches](pull-requests.md).
- [Código local recuperado que aguarda integração](recovered-work.md).
- [Arquivo por família de branches](archive/README.md).
- [Catálogo completo em JSON](catalog.json), com o destino e o SHA original de todos os 1845 ramos.

## Linhas de integração

| Branch | Finalidade |
|---|---|
| [`solo-integration`](https://github.com/cinelelo-droid/veridian-os/tree/solo-integration) | Ramo predefinido do repositório. |
| [`integration/native-alpha`](https://github.com/cinelelo-droid/veridian-os/tree/integration/native-alpha) | Integração das lanes de desenvolvimento Native Alpha. |
| [`wave1/integration`](https://github.com/cinelelo-droid/veridian-os/tree/wave1/integration) | Linha de integração Wave 1, com o histórico das frentes funcionais, corretivas e de revisão. |
| [`wave1-integration`](https://github.com/cinelelo-droid/veridian-os/tree/wave1-integration) | Nome usado como base por PRs Wave 1 existentes; mantido para essas dependências. |

`solo-integration`, `integration/native-alpha` e Wave 1 têm históricos distintos. Os dois nomes Wave 1 apontam para o mesmo commit no inventário e mantêm os PRs existentes. Escolhe a base correspondente à frente de trabalho e confirma o destino no PR. As contagens de commits no catálogo ajudam a comparar os históricos.

## Organização dos ramos mantidos

| Grupo | Ramos |
|---|---:|
| Integração | 4 |
| PRs abertos e respetivas bases | 67 |
| Desenvolvimento em worktrees locais | 26 |
| Trabalho local recuperado por integrar | 10 |
| Trabalho único pendente de integração | 90 |
| Compatibilidade com ferramentas | 1 |
| Relatório da recuperação local | 1 |

## Convenções para continuar

- `feat/<tema>`: funcionalidades; `fix/<tema>` e `corr/<tema>`: correções.
- `audit/<tema>`, `rev/<tema>` e `review/<tema>`: auditorias e revisões.
- `lane/NN-<tema>`: frentes coordenadas de desenvolvimento.
- `recovery/AAAA-MM-DD/worktree/<origem>`: snapshots de trabalho local em curso.
- `archive/AAAA-MM-DD/<nome-original>`: tags anotadas para branches arquivados.

Os nomes usados por PRs, worktrees e ferramentas existentes foram mantidos. O trabalho único pendente está listado em `active.md` para revisão e integração futura.

## Critério de arquivo

Foram arquivados os ramos cujo commit final já é alcançável por uma linha de integração mantida e os checkpoints históricos da recuperação local. Cada tag aponta para o commit original, sem alteração do seu conteúdo ou do histórico. Os ramos associados a PRs abertos, worktrees locais, ferramentas e trabalho único pendente continuam mantidos.

A publicação da tag e a comparação do seu commit ocorreram antes de retirar o nome antigo da lista de branches. Os ramos antigos só foram retirados quando o SHA remoto ainda correspondia ao SHA inventariado. Foi também verificado um bundle offline com os 1845 ramos e a tag preexistente.

## Recuperar um ramo arquivado

Localiza o nome e a tag no [arquivo](archive/README.md). Por exemplo:

```bash
git fetch origin tag "archive/2026-10-31/feat/nome-do-ramo"
git switch -c "feat/nome-do-ramo" "archive/2026-10-31/feat/nome-do-ramo"
git push -u origin "feat/nome-do-ramo"
```

Substitui `feat/nome-do-ramo` pelo nome exato do catálogo. O último comando volta a publicar o ramo quando essa recuperação for necessária.

Os ficheiros locais originais e o código das linhas de integração foram preservados. Esta organização altera referências e documentação; o estado de validação funcional de cada frente continua a ser o registado nos seus testes e PRs.
