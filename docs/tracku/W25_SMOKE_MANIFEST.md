# Selected-manifest preflight and snapshot for the smoke gate

Lane `w25-smoke-manifest`, branch `corr/w25-smoke-manifest`.
Base: `5bf90e320dfcb283c84c25ea8caa9b017c0f8bf7`, incorporating
integration `ed65093a` and the previously published feature chain.

## Behavior

The smoke gate previously ran the member parser before processing help
or flags, resolved environment paths after changing to the repository,
and hid reader status in process substitution. It separately reread the
members for init features, builds and staging, after creating output.

`tools/check-boot-smoke.sh --manifest PATH` now uses the unchanged shared
reader. The explicit flag overrides `USERLAND_MANIFEST`; relative overrides
use the caller directory; the default stays repository-local. Grammar,
required-roster and reader-status checks precede output creation and builds,
including with `--skip-build`. Manifest failures return HARNESS-FAIL (3)
without creating an artifact directory or sidecar. Help does not invoke
the parser and now lists the actual options.

The checked member array supplies the default init features and both
build/staging loops. Explicit init-feature flags override non-empty
`TCG_SMOKE_INIT_FEATURES`, which overrides the selected init row. As before,
an empty feature environment uses the manifest default, while an explicit
empty feature flag remains empty. The echo wrapper forwards the same
options to the gate.

The marker arrays and their helper functions, compiler recipes, tar
semantics, QEMU topology, serial/probe stream, readback checks, and runtime
exit handling keep their base bytes. The entire script tail from
`# --- boot under TCG` onward is byte-identical. The shared reader, CLI,
all TCG runners, release tool and default 21-member manifest are unchanged.

## Verification

```sh
python3 tools/test-smoke-manifest.py -v
python3 tools/test-manifest-runners.py -v
python3 tools/test-release-manifest.py -v
python3 tools/test-manifest.py -v
python3 tools/test-verify-echo-readback.py -v
```

The smoke tests reuse the sixteen actual-runner preflight scenarios and
add ten smoke-specific methods. Five check the actual init Cargo arguments,
including empty flags and environment priority. The other methods cover
help without parser execution, skip-build reader failures, echo-wrapper
forwarding, and build/staging snapshots with and without optional members.
The baseline reports 26 failed methods, including expectations for the new
flag. All 26 methods pass on the corrected gate.

Each test copies the actual gate, helper and parser bytes to a temporary
repository. Bash/Python execute normally; firmware and disk inputs are
fixtures. Most cases stop at a recording Cargo call; the feature cases
stop at the init build. The two staging cases simulate binary outputs,
run real tar, inspect member names and package bytes, and deliberately
stop before FIFO setup or any QEMU invocation. They assert exactly one
check and one members call; a second members call is configured to fail.
The selected 22-member profile yields 20 or 21 tar entries depending on
the optional-member flag. These tests provide no compilation or boot proof.

Three existing source pins are re-aimed to the shared read and cached init
row, retaining their echo/guest/provenance assertions. No host module is
added; one sorted successor admission and one TRACK-U END row register
this lane.

## Records and integration

Receipts: `kernel/logs/w25-smoke-manifest/`.
Commands: `kernel/logs/solo-integration/w25-smoke-manifest.cmd.txt`.
The integration merge retained both parents' declarations and ledger rows,
including a still-valid audit-acpi successor admission. Its conflicting
active arch/mm/syscall/total LoC cells were recounted from the merged source.
The auto-merged frozen manifest matches fresh derivation; both manifest
transitions from the previous branch pass amendment-provenance validation.
Inherited whitespace in upstream evidence logs was preserved and recorded.

After this base, production Rust, userland manifest, frozen surface and
normative documents are unchanged. The prior parked work remains preserved.
