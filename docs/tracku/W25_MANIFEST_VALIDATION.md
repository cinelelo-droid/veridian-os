# Manifest staging-field validation

Lane `w25-manifest-validation`, branch `corr/w25-manifest-validation`.
Base: `a4c5da6ce9039716eb534f9a731443998da03ce4`, incorporating
integration `ba94bf018ecf9f43d7557c01e905a7ebc76587f0` and the published
tooling chain through `5a312cf7`.

## Behavior

The parser previously overwrote repeated top-level schema declarations.
It accepted a pipe within any staging field, producing extra columns,
and NUL characters, which Bash command substitution silently removed.
The roster check accepted empty package/ELF fields and arbitrary optional
flags, so malformed compositions reached builds and output preparation.

The parser now refuses duplicate schemas and `|`/NUL in the seven staging
fields, with file/line/key diagnostics. Both `check` and `members` return
1 for these grammar errors, with no partial staging output or traceback.
Notes remain outside the staging stream and may contain a pipe.

`check` additionally rejects blank/whitespace-only required name, kind,
ELF and package values. Optional flags must be exactly `yes` or `no`;
omission still means `no`. Empty features and notes remain valid; services
may omit or leave run empty. The existing program run/staging rules apply.
`members` retains its grammar-reader role without a full-roster check.
Valid input values are preserved verbatim; the canonical 21-member output,
CLI option/path rules and consumer scripts retain their previous bytes.

The existing shared preflight propagates these errors before build/output
work. The 17 manifest-selectable runners and release keep status 1;
the smoke gate keeps HARNESS-FAIL (3). Release verify errors preserve the
existing release manifest and previous rebuild contents.

## Verification

```sh
python3 tools/test-manifest.py -v
python3 tools/test-manifest-runners.py -v
python3 tools/test-release-manifest.py -v
python3 tools/test-smoke-manifest.py -v
python3 tools/test-verify-echo-readback.py -v
```

Nine added CLI methods cover repeated/overwritten schemas, every staging
field with a pipe or NUL, all required fields empty or whitespace-only,
invalid optional flags and valid controls. Both commands are exercised for
grammar errors. Five added common preflight methods exercise those errors
on all 17 runners and the existing release/smoke fixtures. A further
release method verifies that five invalid selections preserve prior output
in verify mode.

The baseline runs on the new tests and unchanged base parser: CLI 26
methods with 47 failing subtest cells in six methods; runner matrix 359
methods with 85 failures; release 28 methods with 10 failing cells in six
methods; smoke 31 methods with five failures. All baseline failures belong
to the newly added defect cases. Existing cases and new valid controls pass.

Tests execute the actual Python CLI and Bash consumers. Recording Cargo
stubs stop valid preflight scenarios without compiling; failed selections
must leave no Cargo trace or new output. Existing smoke staging tests use
real tar and fixture binaries, stopping before any QEMU invocation. These
fixtures provide no compilation, release reproducibility or guest-boot proof.

No host module is added and no existing source pin is changed. One sorted
successor ROWS admission and one appended TRACK-U END row register the lane.

The corrected tree passes 26 CLI, 359 runner-matrix, 28 release, 31 smoke
and seven echo-verifier methods: 451 Python tests. The selected host suite
passes 76/76 (14507 filtered out), for 527 passing local tests overall.
Both required compilation checks pass, plus the kernel profile adding
`vspace-map-anon,bringup-self-tests,component-manifest` to the five-feature
configuration. The ABI guard passes on committed content with an empty
provenance walk from the lane base. The follow-up changes only records;
the guard is repeated before push. No full host suite, guest boot, hardware,
release reproducibility or CI result is claimed.

The first head run exposed a fixture error: optional-value replacement
matched a header comment. It was changed to target the declaration, then
the corrected suites were replayed against an isolated copy of the base
parser and against the corrected tree. The recorded baseline failures use
those final test bytes; replay input hashes and failed-method sets are saved.

## Records and integration

Receipts: `kernel/logs/w25-manifest-validation/`.
Commands: `kernel/logs/solo-integration/w25-manifest-validation.cmd.txt`.
The integration merge preserves both parents' declarations, MODS/ROWS and
ledger/finding labels. Three append conflicts retain both parent blocks;
the incoming scheduler auto-merges with the published feature chain.
The ABI guard passes on the merge. Incoming evidence whitespace and CRLF
source-line warnings are recorded without changing upstream bytes.

After the lane base, production Rust, default manifest, shared reader,
all runner/release/smoke scripts, frozen surface, normative docs and CI
are unchanged. The prior parked work remains preserved.
