# Superseded Evidence

The following R1 files were misleading or incomplete and have been removed from the final evidence tree.

| File | Former SHA256 | Reason |
|---|---|---|
| r1-v2-cumulative-hash.raw.log | 39a8f9ef0e9ded01cc08e391d21f1328704b69da1e98c9d943efbc88e4c3eb0f | Accidentally stored the entire 690655-byte V2C.R2 patch; introduces trailing whitespace. Superseded by r2-v2-cumulative-hash.raw.log (truthful one-line sha256sum output). |
| r1-v2-cumulative-hash.exit | 9a271f2a916b0b6ee6cecb2426f0b3206ef074578be55d9bc94f6f3fe3ab86aa | Paired exit file for superseded raw log. |
| r1-diff-check-before.raw.log | 53ef728a2c65bd9985153a3cc9dc22d4e13c2b4bf585f923e0a9ec6e8f90e222 | Pre-commit capture; superseded by R2 pre-commit quality proof. |
| r1-diff-check-before.exit | 53c234e5e8472b6ac51c1ae1cab3fe06fad053beb8ebfd8977b010655bfdd3c3 | Paired exit file for superseded raw log. |
| r1-status-before-commit.raw.log | 8b88daae841535da65d99c8b6abe0bef2fee5f09db59c552ae5f75f714fa3f02 | Pre-commit capture; superseded by R2 final external status. |
| r1-status-before-commit.exit | 9a271f2a916b0b6ee6cecb2426f0b3206ef074578be55d9bc94f6f3fe3ab86aa | Paired exit file for superseded raw log. |

## V2 Cumulative Hash Correction

R1 capture accidentally stored the entire patch. R2 supersedes it with the actual sha256sum output:

```
39a8f9ef0e9ded01cc08e391d21f1328704b69da1e98c9d943efbc88e4c3eb0f  validation-integration-v2c-r2-final-cumulative.patch
```

The authoritative patch remains an external artefact.

## Locked-Test Hash Correction

The incorrect statement "Locked-test cumulative SHA256 (concatenated) = 6c5122cf..." is removed.
The authoritative locked hash is the SHA256 of the canonical manifest bytes:

```
55517085ed9e4ff06f0e1eda41b48c38e07ab682f4cd75e803d2215aa5a1aeac  LOCKED_TESTS.sha256
```
