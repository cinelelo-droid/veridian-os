# Composition runner manifest preflight

Lane `w25-runner-manifest`, branch `corr/w25-runner-manifest`.
Base: `e2c034b8dfcf5f79a8ab61b37125345f146c83da`, incorporating
integration `57d6da8c` and the previously published feature chain.

## Problem and resulting behavior

The primary composition runner checked whether the `--manifest` file
existed, then called `manifest.py members` without that path. A selected
22-member profile therefore produced the default 21-member roster. An
explicit profile also failed to override a different `USERLAND_MANIFEST`.

The runner now passes the selected path explicitly to both `check` and
`members`. Its default is the repository manifest; relative flag and
environment overrides resolve against the caller's directory, including
paths with spaces. Empty overrides report a diagnostic.

Grammar and required-roster validation run before artifact directories,
dependency checks for Cargo/QEMU, or any build command. Invalid profiles
therefore report their manifest error without starting a build. The
staging roster captures the `members` exit status directly. A failed
reader's partial output and an empty successful result stop preflight.

The declared-member array and build/staging consumers keep their existing
seven-column format. Help still exits before reading any profile.
QUICKSTART and CONTRIBUTING document the path and validation behavior.

## Local verification

```sh
python3 tools/test-userland-runner-manifest.py -v
python3 tools/test-manifest.py -v
bash -n tools/run-userland-tcg.sh
```

The 16 new tests execute the actual Bash runner and actual Python parser
in temporary directories. Cargo is replaced by a recording stub that
stops with exit 81 at its first build call. No package compilation or
QEMU execution occurs in these tests. Two reader-status cases replace
only the `members` subprocess; `check` still uses the real parser.

The base runner reproduces 12 failures and 4 passes. The corrected runner
passes all 16 tests: selected roster, path precedence and spaces, invalid
grammar/roster/encoding, missing and empty paths, reader failures, empty
output, and help. The existing 17 CLI tests also pass.

The 21 selected host compatibility tests pass. Default kernel checking,
the documented featured 11-package check, and a component/bringup profile
check pass. The committed ABI-freeze guard passes. No full host-suite
verdict is inferred from the selected tests.

The test scope ends at preflight or the first build call. Guest boot,
staged ELF contents, and hardware behavior are outside this evidence.
This lane updates `run-userland-tcg.sh`; other milestone runners retain
their independent implementations.

## Records

Evidence: `kernel/logs/w25-runner-manifest/`.
Commands and gates: `kernel/logs/solo-integration/w25-runner-manifest.cmd.txt`.
One appended TRACK-U row and one sorted successor ROWS admission record
this Python/Bash tooling lane. No host module declaration is added.
Production Rust, the userland manifest, the manifest CLI, guest command
stream, and ABI are unchanged relative to this lane's base.
