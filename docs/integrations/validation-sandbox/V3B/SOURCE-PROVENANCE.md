# V3B Source Provenance

## Canonical validation source (audit reference only)

| item | value | verified |
|---|---|---|
| repository | /mnt/c/Users/leo1l/veridian-validation-v7.3r7-authoritative | ✓ |
| HEAD | e2cf8307c5d952d06d2a2f751511cf4a827b1779 | ✓ exact (`logs/v3b-valsrc-head`) |
| status | empty | ✓ (`logs/v3b-valsrc-status`) |

NOT used: the dirty detached validation sandbox `c9b88a7…`; the rejected
master `3aee093…`. Canonical validation inputs remain AUDIT REFERENCES
ONLY — nothing was imported from them in V3B.

## Frozen VFS source and VFS-1D checkpoint

| item | value | verified |
|---|---|---|
| canonical source-freeze commit | c04034e238a4b1acb800988eaacff9fd91543059 | ✓ (D1-04) |
| freeze tree | 3a350c5bd48b3025d849ce2c6793c30bebeafbb3 | ✓ (D1-04) |
| verified reconstructed repository | /mnt/c/Users/leo1l/veridian-vfs-stage7g-r1-reconstructed | ✓ (used for freeze blob comparison in D1) |
| VFS-1D final HEAD / re-audit base | 7d459be6b6fc12d21cf55dab697d3dff1cd805b2 | ✓ (D1-01) |
| VFS-1D functional commit | a7da5b579e62968cfdafbd7d48bc24e7f9c8a210 | ✓ (D1-01) |
| VFS-1C.R1 baseline | f2c7e7b009d6bb0a9089a386dd197b6aa684cec8 | ✓ (cumulative-patch baseline) |
| production crate | crates/veridian-vfs-core, package veridian-vfs-proto, 17 canonical files, 1169 unit tests, 1 doctest, 18 live opcodes | ✓ (D1-05/06/09/14) |

## VFS-1D artefacts — verified by SHA256 (all OK, none absent)

| artefact | SHA256 |
|---|---|
| functional patch | a7d0861a6f0f405186cf91e240a8f726005503707f9d7321b35b4a2f0a8ef454 |
| final audit ZIP | 7e192a9da9755c7909657e328a23cb87982896249912b14992d483b0509b69c6 |
| log bundle | 38aabe00b5a36513165ae3a0a20cff1d03dabd9a802693f6f15a20ffd29429af |
| clean-room ZIP | 0fcad7f504ab5c0ddfbd10ef4ed8c0b6c967c7437e85aa83723391ab6c5e765a |
| R1 evidence patch | 9e5b350f22f2d0b97b26c7e6c81ed615f750661f7c0b8e915b3f3c842d979574 |
| R1 cumulative patch | 35dc58979a3d9b40bdd841fae384cfcfa8b8f4f64f5ebefef9720ce30c0e0f2d |
| patch proof ZIP | 563e5fbbc0935370dc642d8e09d5dbba25f3ce7e7d95369fd03dfc609501f844 |

Verification capture: `logs/v3b-artefact-verify.*` (recorded in
/mnt/c/Users/leo1l/veridian-validation-v3b-preflight/). The committed Git
checkpoint is authoritative regardless of artefact presence; here all
seven artefacts were present and exact.

## Ancestry (Generic Foundation chain)

V2C final `bece5be55848ad61d590262ca10c0a5bb18eaa72` and V3A.R3 final
`7f9bbbd075eebc2c3d5e519f984312399469d6ac` are both ancestors of
`7d459be…` (`logs/v3b-ancestry-*`, exit 0). See
GENERIC-FOUNDATION-INTEGRITY.md.
