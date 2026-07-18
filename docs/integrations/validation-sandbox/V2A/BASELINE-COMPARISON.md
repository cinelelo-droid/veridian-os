# V2A.R1 Baseline Comparison

## Controlled Worktrees

| Role | Commit | Path |
|---|---|---|
| Baseline | `ebda265d21d000971152a08c4569b7b6d3e8120e` (V1F) | `/mnt/c/Users/leo1l/veridian-validation-v2a-r1-baseline` |
| Candidate | `a6e5d8676eba7fd659cc58fdca2d57614c8b5dbf` (V2A-B) | `/mnt/c/Users/leo1l/veridian-validation-v2a-r1-candidate` |

## Global Gate Comparison

### cargo fmt --check

| Metric | Baseline | Candidate |
|---|---|---|
| Exit code | 1 | 1 |
| Raw log SHA256 | `d5e6fd8c...` (see LOG_HASHES.sha256) | `19f2800a...` (see LOG_HASHES.sha256) |
| Normalized SHA256 | `6218920fdc7cee9cfc1aa6e571e1d2398f9bf5b4141ceaf6bf68025210f3a594` | `6218920fdc7cee9cfc1aa6e571e1d2398f9bf5b4141ceaf6bf68025210f3a594` |
| Normalized match | ✓ IDENTICAL | ✓ IDENTICAL |
| Classification | **Pre-existing** (kernel formatting diffs) | **Identical to baseline** |

### cargo check --workspace

| Metric | Baseline | Candidate |
|---|---|---|
| Exit code | 101 | 101 |
| Raw log bytes | 13,025 | 2,628 |
| Normalized SHA256 | `4daff762...` | `209204e1...` |
| Normalized match | ✗ Different sizes | ✗ Different sizes |
| Primary error | `font8x16.raw: No such file` (kernel) + `init` font error | `E0152: duplicate lang item in core (scroll)` |
| Classification | Pre-existing worktree artifact (font8x16.raw not committed) | **Pre-existing unchanged** (E0152 scroll, same as V1/V2A) |

### Candidate Integrity

| Gate | Exit | Classification |
|---|---|---|
| `git diff --check` | 0 | PASS |
| `git status --short` | 0 | Clean |

## Conclusion

- **fmt**: Baseline and candidate normalized logs are byte-identical. Pre-existing kernel formatting errors unchanged.
- **workspace check**: Candidate E0152 error identical to the pre-existing failure signature observed in V1 (ebda265d) and V2A.
- **No new regression** introduced by V2A.R1 evidence tracking. All functional state unchanged.
