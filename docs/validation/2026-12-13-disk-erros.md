# L2 2.4 — erros tipados no namespace `disk:` (2026-12-13)

Caminho: shell -> D3 (`blkfs` domain) -> `blkfs-svc` -> `blkfs-core`.
Nenhuma linha ABI congelada foi alterada (os codigos D3 `NO_SPACE`, `TOO_MANY_FILES`,
`FILE_TOO_LARGE`, `NOT_FOUND`, `IO` ja existiam). `check-abi-freeze.sh` falha, mas por
drift historico (SYS_PRINT, ASSIST_*), identico sem esta alteracao; nao toca nos
ficheiros deste commit.

| Caso | Antes | Depois | Evidencia |
|---|---|---|---|
| Ficheiro inexistente | `cat: err not-found` | `cat: file not found` | boot `--disk-probe errors`; teste svc `l2_2_4_typed_errors_and_recovery` |
| Nome demasiado longo (>32 B) | `write: name exceeds the 32-byte wire bound` (so na shell; core `NameTooLong` -> `malformed`, inalcancavel pelo fio de 32 B) | `write: name too long` (idem `cat`/`append`/`rm`) | boot `errors`; teste core `l2_2_4_typed_errors_every_name_op` |
| Demasiados ficheiros (8) | `write: err too-many-files` | `write: too many files`; DELETE liberta slot e o CREATE seguinte passa | boot `errors`; testes svc + core |
| Ficheiro demasiado grande (extensao fixa ~512 KiB) | `write: err file-too-large` (marcador svc do CREATE dizia `malformed` para `NoSpace`) | `write: file too large`; ficheiro e sessao ficam intactos; marcador svc corrigido | teste svc `l2_2_4_file_too_large_keeps_content_and_session_usable` (so host: uma linha de shell de 128 B nao enche 512 KiB num boot) |
| Disco cheio | n/a | `write: disk full` (codigo D3 `NO_SPACE` mapeado na shell) | **Nao ha condicao distinta no formato D2**: extensoes fixas por ficheiro, logo "cheio" = ficheiro cheio (`file too large`) ou tabela cheia (`too many files`). O codigo 7 nunca e emitido hoje. |
| Erro de bloco | `err io` | `disk i/o error` | so mapeamento (sem injeccao de falha em boot) |

Implementacao: `DISK_NS` em `shell/src/main.rs` (marcado em `fs_open` quando o servico e
`blkfs`) escolhe, em `fs_err_show`/`u13_err`, o texto legivel; `tmp:`/`blk:` mantem o
formato `verb: err <tag>`. A linha `[SHELL] <verb> err code=N tag=...` na COM1 mantem-se.
Limite conhecido: o flag reflete o ultimo `fs_open`, logo num `cp` entre espacos de nomes o
texto segue o fornecedor aberto em ultimo.

Sonda de boot: `tools/check-boot-smoke.sh --disk-probe errors` (cat inexistente, nome de
33 B, 9 criacoes) exige as tres linhas na serie. Resultado: PASS, linhas observadas
`cat: file not found`, `write: name too long`, `write: too many files`.
