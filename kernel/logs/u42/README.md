# U42 validation receipts

Content commit: `9ae7479f1daeee0db89e2fae2721b165076e9a74`, stacked
on published U41 `aa2a268ebe23863c8561737b72e52495211a77c7`.
Operator behavior and boundaries: `docs/tracku/U42_ELASTIC_TMPFS.md`.
Exact commands and exclusions: `kernel/logs/solo-integration/u42.cmd.txt`.

- `host/native-31.log`: actual storage, dispatcher, copy client, codecs,
  bounded runtime pulls and session table, with host IPC/pre-binding hooks.
- `host/storage-13.log`: production allocator tests, also executed in
  the 31-test driver and 157-test library selection. Counts overlap.
- `host/regressions-157.log` and `host/regression-command.json`: final
  selected regression invocation, with 13 named inherited exclusions.
- `host/initial-selection.log`: initial 154 pass/14 fail, before the
  retired direct-indexing source needle was re-aimed to `arena.write`.
- `host/inherited-baseline.log` and `host/inherited-pins.json`: those
  13 inherited failures checked with the same compiled pin binary
  re-rooted onto the U41 source archive, not a separately compiled base
  crate. Their failing kernel/ledger/SHELL witnesses are unchanged.
- `host/observer-4.log`: host transport/ELF observer tests, not TCG proof.
- `build/`, `abi/`, `gates.json`: native image/checks and full freeze guard.
- `integration/latest-abi-failure.log`: detached-head guard failure on
  upstream `D3Session.pull_stage` at fetched integration `398b816a5`.
- `tcg/`: final image/source hashes, raw-byte session outcomes, normalized
  serial, stderr, observer failure and read-only QMP diagnosis. TCG/max/smp1,
  fixed shift-3 clock, native U3WIRE/prompt reached, first `m` of `mounts`
  sent without echo in 30 seconds, zero completed commands, verdict BOUND.

The full host suite and new filesystem-operation TCG pass are not claimed.
Optional assistant omitted; no KVM/SMP/performance/inference/hardware claim.

`receipts.json` separates raw and saved SHA-256/byte/LF counts. Raw scratch
files remain intact. Saved textual logs alone replace CRLF with LF, strip
trailing space/tab/CR and drop terminal blank lines; JSON is byte-verbatim.
The observer evaluates original raw bytes before normalization.
`retain-evidence.py` contains the exact normalization/retention operation.
`source-sha256.json` identifies the implemented content and pin bytes;
`host/source-sha256.json` identifies the behavioral driver inputs.
