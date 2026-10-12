# U43 evidence

Content head: `7d72f5db416609e572548e5638e7c44a49887769`.
`validation.json` is the gate summary and raw/saved artifact receipt.
The lane narrative is `../solo-integration/u43.cmd.txt`.

- H: `host/native.log` executes 57 production-body tests with registry,
  clock/reaper and final child-object allocation replaced by explicit
  host hooks. Actual provider, storage, session, reader, preflight,
  staging and client bodies are used. This is not native thread creation.
- H: `host/regressions.log` is 201/0; five U43 pins are included.
  `host/regression-command.json` records the exact command and skips.
  `host/initial-selection.log` was 193/24. Eight own source/wire pins
  were updated; sixteen remaining source-pin failures reproduce in
  `host/inherited-source-pins.log` at the pre-U43 source snapshot.
  The same current binary is re-rooted, not independently recompiled.
  No full-suite-green claim. The two observer logs contain four tests each.
- Builds: default check, featured check and native release image PASS.
  `build/image.json` records source/image hashes and staging demands:
  shell 96/100, tmpfs 37/59, pm 34/128 (demand/reservation).
- ABI: gated regeneration covers 15 rows with two naming markers;
  `abi/content-head.log` checks all 97 manifest-touching transitions.
- T: `tcg/fixed-clock/` is QEMU 10.0.13, TCG/max/smp1, instruction
  clock shift3/sleep=on. `help` completes; packaged `run app` parses
  but the next prompt never arrives within 120 seconds. No copy or
  tmpfs execution completes. `tcg/default-clock/` has zero commands
  and no U3WIRE within its 120-second boot bound. Both verdicts BOUND.
- `tcg/observer-before/` retains the earlier input observer bound:
  console diagnostics interleaved the real echoed `run app` bytes.
  The observer was corrected and tested; response assertions retain
  every raw byte. This earlier bound is not an execution result.
- The tested native ELF/EFI/kernel/disk bytes are identical to the
  final content-head build. Tar members are byte-identical; only
  mtime/checksum headers changed. `tcg/image-comparison.json` proves
  this, and names the comment-only source-hash difference.

Saved `.log` files normalize CRLF, trailing whitespace and terminal
blank lines for review. Receipts distinguish the raw and saved hashes,
byte counts and LF counts. Each serial `.b64` decodes to the exact raw
capture, including prompt spaces and diagnostic interleaving. JSON is
byte-verbatim. No binaries, disk/firmware images or build targets are
tracked. No KVM or hardware execution claim; no cause of the TCG
frontiers is inferred from the QMP snapshots.
