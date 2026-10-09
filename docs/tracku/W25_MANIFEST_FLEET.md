# Shared manifest reader for TCG composition runners

Lane `w25-manifest-fleet`, branch `corr/w25-manifest-fleet`.
Base: `4a6a495b8354e1abe5a62cc3dae8c5081279e0c0`, incorporating
integration `53d07ad0` and the previously published feature chain.

## Behavior

Sixteen milestone runners still verified a selected `--manifest` file
while reading the default roster. They also resolved relative overrides
from the repository and hid a reader's status in process substitution.

All 17 TCG runners advertising `--manifest` now use the shared
`tools/manifest-roster.sh` reader, including the composition runner fixed
in the preceding lane. The function accepts repository, caller directory,
and selected path. An explicit flag takes precedence over the environment;
relative overrides use the caller directory; the default is repository-local.

The reader checks grammar and the required userland roster, then captures
the selected members and their exit status. It publishes `manifest_path`
and `manifest_rows` only on success. Missing, invalid, empty, or failed
inputs produce a diagnostic before dependency checks, artifact creation,
or build work. Help still exits before manifest reading.

The selected profile is passed explicitly to both Python operations.
The seven-column stream and default 21-member image remain unchanged.
Each runner's build/staging functions, guest commands, and boot/log checks
are byte-identical from `tar_entries=()` onward.

## Verification

```sh
python3 tools/test-manifest-runners.py -v
python3 tools/test-manifest.py -v
```

The matrix discovers runners by their advertised `--manifest PATH` option.
It reuses the 16 actual-runner tests for each of 17 runners: 272 cases.
The base reproduces 192 failures, 12 per unfixed runner; the previously
corrected composition runner passes all 16 cases. Two additional function
tests check failure leaves the previous roster intact and that the shared
reader works outside the repository directory.
All 274 tests pass, as do the existing 17 manifest CLI tests.

The tests execute real Bash and the real Python parser. A recording Cargo
stub stops at the first build call. Reader-status cases replace only the
`members` subprocess. Package compilation and guest execution are outside
these tests; the tests are local evidence, not a TCG boot verdict.

The existing composition host pin now verifies delegation to the shared
reader and its explicit selected-path call. Its guest-stream assertions
are kept. The separate smoke runner and its pin retain their prior bytes.
No host module declaration is added; one sorted successor-row admission
and one TRACK-U END row register this tooling lane.

The selected compatibility host tests pass 21/21 (14,327 filtered out),
giving 312 passing local tests across the three final test runs. The
default kernel check and the documented 11-package, five-feature check
both exit 0. The committed-content ABI guard passes with identical frozen
surface and an empty provenance walk. All 17 runner help/syntax checks,
the shared reader syntax, and the two Python test-file syntax checks pass.

## Records and scope

Receipts: `kernel/logs/w25-manifest-fleet/`.
Commands: `kernel/logs/solo-integration/w25-manifest-fleet.cmd.txt`.
Production Rust, the manifest CLI, userland manifest, and ABI are unchanged
relative to this lane's base. The release tool and runners without a
`--manifest` option keep their own entry points.
