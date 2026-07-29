# RB1 evidence index

Each evidence item is a five-file tuple: command, cwd, environment, raw output and exit status.

| evidence_id | tuple_files | command_scope | exit | result |
|---|---|---|---|---|
| rb1-pinned-object-audit | logs/rb1-pinned-object-audit.command.txt;logs/rb1-pinned-object-audit.cwd.txt;logs/rb1-pinned-object-audit.environment.txt;logs/rb1-pinned-object-audit.raw.log;logs/rb1-pinned-object-audit.exit | exact target/source/freeze Git object audit | 0 | PASS |
| rb1-source-generation | logs/rb1-source-generation.command.txt;logs/rb1-source-generation.cwd.txt;logs/rb1-source-generation.environment.txt;logs/rb1-source-generation.raw.log;logs/rb1-source-generation.exit | fresh source extraction and 27/12/12/39 counts | 0 | PASS |
| rb1-anchor-reconciliation | logs/rb1-anchor-reconciliation.command.txt;logs/rb1-anchor-reconciliation.cwd.txt;logs/rb1-anchor-reconciliation.environment.txt;logs/rb1-anchor-reconciliation.raw.log;logs/rb1-anchor-reconciliation.exit | 6/6 line drift and 6/6 wrong checkpoint | 0 | PASS |
| rb1-surface-hash-verification | logs/rb1-surface-hash-verification.command.txt;logs/rb1-surface-hash-verification.cwd.txt;logs/rb1-surface-hash-verification.environment.txt;logs/rb1-surface-hash-verification.raw.log;logs/rb1-surface-hash-verification.exit | byte/hash verification | 0 | PASS |
| rb1-negative-controls | logs/rb1-negative-controls.command.txt;logs/rb1-negative-controls.cwd.txt;logs/rb1-negative-controls.environment.txt;logs/rb1-negative-controls.raw.log;logs/rb1-negative-controls.exit | 14 required + 29 retained mutation matrix | 0 | PASS |
| rb1-verifier-positive | logs/rb1-verifier-positive.command.txt;logs/rb1-verifier-positive.cwd.txt;logs/rb1-verifier-positive.environment.txt;logs/rb1-verifier-positive.raw.log;logs/rb1-verifier-positive.exit | read-only RB1-C01..C10 verifier | 0 | PASS |
