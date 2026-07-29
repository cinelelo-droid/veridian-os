# RB1 authority-layer audit

The authority model is separated into L0 exact Git facts, L1 source-derived facts, L2 contract derivations and schema metadata.

| audit_id | layer | surface | permitted_authority | forbidden_authority | required_verifier_checks | result | evidence |
|---|---|---|---|---|---|---|---|
| RB1-AUTH-001 | L0 | pinned commit/tree/blob facts | exact Git objects only | working-tree or generated JSON as source authority | RB1-C02;RB1-C05 | PASS | BASELINE.md; SOURCE-PROVENANCE.md |
| RB1-AUTH-002 | L1 | 27 direct + 12 supporting source facts | owner/symbol/signature/span/blob resolved at target commit | normative future contract semantics | RB1-C01;RB1-C03;RB1-C05 | PASS | SOURCE-SURFACE.json |
| RB1-AUTH-003 | L2 | 12 derived entries + InsertHandle future surface | explicit contract derivation with source rationale IDs | live symbol/path/blob/span/production availability | RB1-C01;RB1-C06;RB1-C07 | PASS | CONTRACT-DERIVED-SURFACE.json |
| RB1-AUTH-004 | schema metadata | surface and contract schemas | schema/version/required-field metadata | schema metadata as source fact | RB1-C01;RB1-C02 | PASS | *-SCHEMA.json |
| RB1-AUTH-005 | normative closure | dependent V3C TSV/MD contract tables | resolved authority IDs and explicit L2 rules | orphan references, stale checkpoint hash, ellipsis signatures | RB1-C04;RB1-C07;RB1-C08;RB1-C09 | PASS | verify-d2-contract.py |
