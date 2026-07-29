# RB1 verifier result

The positive verifier passed all RB1-C01..C10 checks, and every required/retained mutation was rejected explicitly.

| result_id | check | observed | exit | evidence | status |
|---|---|---|---|---|---|
| RB1-C01 | authority-separation | PASS | 0 | rb1-verifier-positive.raw.log | PASS |
| RB1-C02 | deterministic-regeneration | PASS | 0 | rb1-verifier-positive.raw.log | PASS |
| RB1-C03 | direct-derived-counts | PASS | 0 | rb1-verifier-positive.raw.log | PASS |
| RB1-C04 | anchor-closure | PASS | 0 | rb1-verifier-positive.raw.log | PASS |
| RB1-C05 | source-reference-resolution | PASS | 0 | rb1-verifier-positive.raw.log | PASS |
| RB1-C06 | derived-surface-honesty | PASS | 0 | rb1-verifier-positive.raw.log | PASS |
| RB1-C07 | normative-authority-closure | PASS | 0 | rb1-verifier-positive.raw.log | PASS |
| RB1-C08 | contract-source-agreement | PASS | 0 | rb1-verifier-positive.raw.log | PASS |
| RB1-C09 | old-checkpoint-eradication | PASS | 0 | rb1-verifier-positive.raw.log | PASS |
| RB1-C10 | D2-decision-integrity | PASS | 0 | rb1-verifier-positive.raw.log | PASS |
| RB1-NEGATIVE-ALL | 14 required + 29 retained negative controls | 43/43 EXPECTED_REJECT | 0 | rb1-negative-controls.raw.log | PASS |
| RB1-POSITIVE-EXIT | read-only verifier exit | exit zero | 0 | rb1-verifier-positive.exit | PASS |
