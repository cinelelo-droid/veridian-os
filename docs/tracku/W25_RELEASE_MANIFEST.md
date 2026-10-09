# Selected-manifest preflight for release builds

Lane `w25-release-manifest`, branch `corr/w25-release-manifest`.
Base: `c3ee052fe23661fc990976ca545cdd30c1ee048a`, incorporating
integration `714b7445` and the previously published tooling chain.

## Behavior

The release command previously resolved environment overrides after
changing to the repository directory. It captured manifest members with
process substitution after the first three build calls, hiding the reader's
exit status. Output creation and `--verify` rebuild-directory cleanup
preceded roster reading.

`tools/release.sh --manifest PATH` now uses the existing shared
`tools/manifest-roster.sh` preflight. The explicit option overrides
`USERLAND_MANIFEST`; relative override paths use the caller directory;
the default stays repository-local. An explicitly empty environment
override is an error. Both Python operations receive the selected path.

Grammar, required roster, reader status and empty-output checks complete
before dependency checks, output creation, build calls or verify cleanup.
A failed preflight leaves an existing release and its prior `.verify`
tree intact. Help bypasses manifest reading. With a valid profile, the
existing verify cleanup still runs and the original build recipe follows.
Output-directory path resolution keeps its existing repository semantics.

The shared reader, CLI, default 21-member composition and all TCG runners
retain their base bytes. The release's staging, packaging, input-manifest
emission and verify comparison are byte-identical from
`stage="$build_dir/build-stage"` onward. Build commands, compiler flags,
firmware discovery, input pins and optional-assistant handling are kept.

## Verification

```sh
python3 tools/test-release-manifest.py -v
python3 tools/test-manifest-runners.py -v
python3 tools/test-manifest.py -v
```

The release tests reuse the sixteen runner preflight scenarios and add
six release-specific methods. These cover flag precedence over an existing
environment profile, reader-failure/empty-output preservation of previous
verify output, invalid-grammar preservation, valid-profile rebuild cleanup,
optional-assistant profile preflight and help preservation.

The baseline runs 22 methods and reports 23 failing cells, including both
reader-status subcases in one method and expectations for the new option.
The corrected release passes all 22 methods and both subcases. The existing
runner matrix passes 274/274 and the existing CLI tests pass 17/17.

Each release test copies the actual checked script, shared reader, parser
and input-file bytes to an isolated temporary repository. Bash and Python
execute normally. Firmware fallback and Git/version metadata are fixtures;
a recording Cargo stub exits 81 on its first build call. No release
artifacts are compiled or packaged by these tests, and they establish no
full-release reproducibility result.

Selected host compatibility checks pass 37/37 (14,336 filtered out),
including all fourteen existing release pins and the bootcheck feature
forwarding checks. Together with the Python runs, 350 local tests pass.
The default kernel check and the documented 11-package, five-feature
check both exit 0. The committed-content ABI guard passes with identical
frozen surface and an empty provenance walk. Bash syntax/help and Python
AST checks also pass.

## Records and scope

Receipts: `kernel/logs/w25-release-manifest/`.
Commands: `kernel/logs/solo-integration/w25-release-manifest.cmd.txt`.
One sorted successor-row admission and one TRACK-U END row register this
tooling lane; no host module or existing source pin is changed. Production
Rust, userland manifest, ABI and normative release documents retain their
base bytes. The prior parked work remains preserved.
