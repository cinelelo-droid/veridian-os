# V3B Generic Foundation Integrity

Before auditing D1–D4, the Generic Foundation imported by V1/V2A/V2B/V2C is
proven intact at the re-audit base `7d459be6b6fc12d21cf55dab697d3dff1cd805b2`
against the canonical validation source
`e2cf8307c5d952d06d2a2f751511cf4a827b1779`
(`/mnt/c/Users/leo1l/veridian-validation-v7.3r7-authoritative`, status
empty; NOT the dirty detached sandbox c9b88a7…, NOT the rejected master
3aee093…).

Machine-readable: `GENERIC-FOUNDATION-INTEGRITY.tsv` (comparator
`tools/foundation-compare.py`, capture `logs/v3b-foundation-compare.*`,
exit 0).

## Result: EXACT

| crate | source files | target files | imported | blob-identical | anomalies |
|---|---|---|---|---|---|
| veridian-validation-core | 8 | 8 | 8 | 8 | 0 |
| veridian-state-machine | 5 | 5 | 5 | 5 | 0 |
| veridian-fault-injection | 2 | 2 | 2 | 2 | 0 |
| veridian-trace | 4 | 4 | 4 | 4 | 0 |
| **total** | **19** | **19** | **19** | **19** | **0** |

Every imported file is Git-blob-identical to the canonical source at
e2cf8307 (all modes 100644). No target-only files; no modified files; no
source-only exclusions (these crates carry no nested lock/config in the
canonical source).

## Cargo manifests: unchanged

All four crate `Cargo.toml` files are `imported-identical`
(blob-equal to e2cf8307), including:
veridian-validation-core `9a24c1607819436879c751f1890725f08e6e67e2`,
veridian-state-machine `41afa4d9062b41367c74d4e2ab18c167e716d583`,
veridian-fault-injection `11e2acf5c51c887666f92d3d56fa417a2807b7bc`,
veridian-trace `89388aa00382abe7f55d5e88c106e3fc125f9749`.

## .cargo/config.toml: no Validation integration delta

`.cargo/config.toml` blob `cc81971122b39d0e44dd8a8be0c94c81865952b9` is
identical at ALL of:

- V2C final `bece5be55848ad61d590262ca10c0a5bb18eaa72`
- V3A.R3 final `7f9bbbd075eebc2c3d5e519f984312399469d6ac`
- VFS-1C.R1 baseline `f2c7e7b009d6bb0a9089a386dd197b6aa684cec8`
- VFS-1D final / re-audit base `7d459be6b6fc12d21cf55dab697d3dff1cd805b2`

→ zero Validation-integration delta across the entire V2C/V3A/VFS span.

## Ancestry: intact

- V2C final chain `bece5be…` is an ancestor of `7d459be…` ✓
  (`git merge-base --is-ancestor`, capture `logs/v3b-ancestry.*`)
- V3A.R3 final checkpoint `7f9bbbd075eebc2c3d5e519f984312399469d6ac` is an
  ancestor of `7d459be…` ✓

The closed V3A evidence (`docs/integrations/validation-sandbox/V3A/**`) and
all earlier Validation evidence (V0–V2) remain committed and unedited.
