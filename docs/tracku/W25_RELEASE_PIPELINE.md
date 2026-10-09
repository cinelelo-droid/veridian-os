# w25-release-pipeline — integrity, frozen inputs and completed publication

Branch: `corr/w25-release-pipeline`. Lane base:
`61d5eb93d9b119fd935720f8e221e06dfade17b6`, retaining the published tooling
chain and integrating upstream `459d45f82d0d94a7d0afe0f8b955307c440d2c88`.
A late refresh also incorporates upstream
`587ba83875e3be3a25c2917d9bee4d17efec7f16` (IRQ/IPI correction and memory
audit) after the release implementation commit. Both integrations preserve
registry/ledger/ignore admissions and recount active TCB clusters from merged
source, including the retained vm cluster. The late merge unions both ABI
amendment sets and retains the incoming body hashes/tail extraction change.
No kernel implementation is authored by this phase; cap/space and syscall/mod
merge automatically, while the other incoming production files retain their
incoming bytes. Relevant host and compilation gates are repeated after it.
The first post-merge host run exposed a stale central FATAL census (two
recorded, four actual after the incoming GP/PF emergency prints). Its value
is re-derived to four, and both exact messages join the existing forbidden
scan coverage pin. The failed run is retained alongside the corrected run.

The prior script built directly in its destination, removed a previous
verify rebuild before compilation, silently omitted a missing model, split
special filenames through `xargs`, and compared recorded checksum lines
without checking the actual reference files. A failed build could leave a
partial release or remove useful evidence. An edited reference could still
receive a successful comparison against its unchanged manifest.

## Package and input contract

`tools/release_artifacts.py` implements the standard-library offline
`veridian-release-1` contract. `metadata/userland.toml` is the exact consumed
composition snapshot. Its hash, model hash or `none`, and format version
join the existing input header. The default package contains 29 shipped
files, including 20 individual non-init members; no-assistant contains 28
files and 19 members. Extra valid composition members extend both the tar
and individual file set. The required roster and parser grammar are unchanged.

`check` verifies checksum coverage and bytes, exact composition-derived
layout, normalized PE fields, tar order/type/ownership/mtime/member bytes,
and D1 layout/fixed content/model bytes/zero padding. Shipped symlinks and
unknown root entries are rejected. GNU checksum escaping supports spaces,
backslashes and UTF-8 leaf names. GNU tar uses `--no-unquote` and `--` so
backslashes and initial dashes are literal filenames. Flat ustar names up
to 100 UTF-8 bytes are allowed. Noncanonical init fields are refused before
building instead of being silently ignored; the ratified init and kernel
recipes stay pinned. A larger real-model D1 image is now sector-aligned;
the default and fabricated-model 8 MiB images retain their base byte hashes.

`compare` checks the actual reference and rebuilt trees before comparing
artifact hash maps and input pins. Only the exact source commit/dirty keys
are report-only. A compiler version containing `source_commit=` remains a
strict compiler pin. `--json` gives structured success/error results; usage
errors return 2 and package/drift errors return 1, without Python tracebacks.

## Build and publication contract

The script reads the selected manifest with the existing shared preflight,
copies it privately, and re-reads that copy for all build decisions. It also
copies the required model before Cargo runs. Later caller-file edits cannot
change the consumed roster, model or recorded hashes. The assistant model
must exist and be nonempty; a required assistant cannot be dropped.

An invocation checks the reference and destination before compilation,
holds a repository `flock` for the shared Linux-guest cache, and builds with
a fresh Cargo target in a sibling temporary directory. It validates the
complete package and GNU checksums before publication. The previous valid
directory moves to a backup; the completed staging directory moves into
place; a failed second rename restores the previous directory. Successful
publication removes the validated backup. This is rollback on a rename
failure; it is not a power-loss protocol or an atomic directory exchange.
Unknown nonempty or legacy destinations are preserved and refused.

Build, Linux recipe and normalization failures preserve both an existing
release and a prior completed verify rebuild. A complete rebuild that
differs remains available at `<out>.verify/` with a failed comparison.
Temporary paths created by the current invocation are cleaned on exit.
The clean Buildroot verify recipe is retained, under the same lock.

## Verification and bounds

`test-release-artifacts.py` exercises package corruption, independently
rehashable semantic errors, GNU checksum compatibility, exact input-pin
drift, PE normalization bounds, large disk alignment, and publication rollback.
`test-release-pipeline.py` runs the actual shell script to completion with
recording synthetic compiler/Linux outputs and real tar, checksum, disk,
validation, lock and publication operations. Preflight, manifest CLI,
17-runner matrix, smoke and echo suites remain regression checks.

The two existing `r42_3` pins for inline comparison and PE normalization
are re-aimed at the shared verifier/normalizer. All other release feature,
artifact, historical evidence and normative honesty pins remain unchanged.
No host module or MODS admission is added; only one sorted ROWS admission
and one ledger END row are required. The late integration also updates the
existing central FATAL value and its two explicit message coverage cases.

Final results, baseline defect replay, native compiler checks and source
hashes are recorded with this lane's receipts. Fixture packaging does not
prove native full-release reproducibility, Linux recipe compilation, guest
boot, cryptographic signing, hardware support or CI success. The parked
kernel work remains untouched.
