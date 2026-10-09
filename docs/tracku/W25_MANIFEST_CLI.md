# Userland manifest command

Lane `w25-manifest-cli`, branch `corr/w25-manifest-cli`.
Base: `13d7e0eb86fb6018aa92d1d2e316bae1b5b971f4`, incorporating
integration `143c4ad8` and the previously published feature chain.

## Developer behavior

`tools/manifest.py` can now run from any directory. Its default manifest
is the `manifest/userland.toml` beside the script's repository. Both
`check` and `members` accept `--manifest PATH`; an explicit path takes
precedence over `USERLAND_MANIFEST`. Relative overrides still resolve
against the caller's working directory.

```sh
python3 /path/to/veridian-os/tools/manifest.py --help
python3 /path/to/veridian-os/tools/manifest.py check
python3 /path/to/veridian-os/tools/manifest.py members --manifest ./profile.toml
```

Omitting the command selects `check`. Help succeeds without opening a manifest.
Unrecognised arguments return usage and exit 2. Manifest read, decode,
grammar, and roster errors return diagnostics on stderr and exit 1.
An incomplete member before a complete member of the same name no longer
causes a `KeyError` during roster validation.

`members` keeps its existing seven-column output, order, optional defaults,
and grammar-only behavior. It does not require a complete expected roster.
The normal 21-member stream is byte-identical to the base command's output.

The QUICKSTART program example now uses full-line comments, the syntax
the restricted manifest grammar accepts. A regression test copies that
example verbatim into a profile and validates it with the actual command.

## Verification

Run the command tests without Cargo, QEMU, or third-party Python packages:

```sh
python3 tools/test-manifest.py -v
```

The 17 tests invoke the real CLI in fresh temporary directories. They cover
path precedence, relative paths and spaces, stream compatibility, malformed
and unreadable inputs, validation, usage, help, and the documented example.
The same tests against the base command and base QUICKSTART reproduce
22 failing cases/subtests across 12 methods. The corrected command passes
all 17 methods.

The 20 selected host tests for manifest composition, the runner, QUICKSTART,
and contribution guidance pass. The default kernel check and the documented
featured 11-package check pass. Shell syntax/help checks and the committed
ABI-freeze guard also pass. These are local checks, not a full host-suite run.

Evidence and exact commands are recorded in
`kernel/logs/w25-manifest-cli/` and
`kernel/logs/solo-integration/w25-manifest-cli.cmd.txt`.

## Scope

The new change touches the manifest tool, its tests, contributor guidance,
the QUICKSTART example, and lane records. The only host harness source edit
is the successor-row admission for this Python tooling lane. Production
Rust sources, the userland manifest, and the frozen ABI are unchanged
relative to this lane's base. No guest boot or hardware execution is claimed.
