# U41 evidence

The published implementation is based on integration commit
`df9d1096319cfc7ffc7aa3a05033d7133fa36784`. Read the phase document at
`docs/tracku/U41_PROCESS_CONTROL.md` and run record at
`kernel/logs/solo-integration/u41.cmd.txt` for commands and limits.

- `host/native-44.log`: actual controller/native adapter with host
  parent-helper hooks, actual bounded pull items, actual UART setup
  with a register-write hook, and contract codec tests. The fixture's
  spawn-staging hook is separate; existing RUNV/argv/env pins cover it.
- `host/regressions-135.log`: selected native spawn/wait/argv/env,
  staging and review regressions, including 21 controller tests also
  executed in the 44-test driver. Counts are executions, not distinct
  test cases to add together. The inherited U40 kernel census is skipped.
- `host/observer-4.log`: host socket/ELF tests for the runner's observer;
  these do not count as emulated native-command evidence.
- `build/`: default/featured checks and full native release image build.
- `abi/`: freeze checks on the published phase.
- `inherited-census.json`: initial integration kernel census and empty
  phase kernel diff, explaining the excluded pre-existing pin.
- `baseline/`: independent original init/shell/pm build and the exact
  helper used for the original-base comparison.
- `integration-probe/`: a later integration refresh on `8d91458c2`;
  host/check/build gates passed, but the mandatory ABI guard failed on
  upstream `D3Session.pull_stage`. No U41 shared/manifest change or
  emulated session belongs to that probe. It is not the published base.

All emulated sessions use TCG, CPU max, smp=1 and omit the optional
assistant. Each `tcg/*/image.json` and `session.json` retains the actual
artifact/source hashes, QEMU argv and outcome for that attempt:

- `default-u41/`: historical U41 snapshot, bounded before U3WIRE/prompt
  with default TCG clock. Read-only QMP captures are included.
- `default-baseline/`: original integration init/shell/pm independently
  rebuilt; identical kernel/bootloader bytes reproduce the same default
  clock frontier. These observations do not diagnose a kernel cause.
- `auto-before-uart-change/`: earlier auto instruction-clock snapshot
  reaches U3WIRE and native prompt, then no echo of the first input byte.
- `auto-uart-one-byte/`: auto clock with final console setup reaches the
  existing PIT calibration bound before console runs.
- `fixed3-final/`: final source/ELF snapshot and fixed instruction clock
  (`shift=3,sleep=on`) reaches U3WIRE and native prompt. The first `u`
  of `uptime` is sent but no echo appears within the 30-second observer
  bound. Zero complete commands were sent or completed; verdict BOUND.

The new commands have host/compile evidence. There is no new-command
TCG pass, KVM, SMP, performance, inference or native-hardware claim.
The one-byte UART trigger remains subject to the measured RX/echo
frontier and is not declared a solution to it.

`receipts.json` keeps separate raw and saved SHA-256/byte/LF counts.
Raw scratch files remain unchanged. Saved textual logs replace CRLF
with LF, strip trailing space/tab/CR and remove terminal blank lines;
saved JSON and helper files are byte-verbatim. `retain-evidence.py`
contains the operation used to retain the initial batch. Later gate
logs use its same `retain` function. JSON source/image hashes refer to
original source/artifact bytes, not normalized log bytes.
