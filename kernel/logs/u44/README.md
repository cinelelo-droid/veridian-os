# U44 evidence

Content commit: `8285926637f229621cd45b13229deae74a0c6d16`. See `validation.json` for separate
raw/saved hashes, exact source/image receipts and gate boundaries.

- `host/native.log`: 54 cases executing actual native providers and
  transfer code through host IPC/clock/sector hooks; unchanged native ELF.
- `host/carried-u43.log`: 57 cases. The two drivers share 31 cases
  (80 distinct); these counts are not added to the regression total.
- `host/regressions.log`: 206 selected passes, including five own pins.
  Exact command/env and 16 skips are in `regression-command.json`.
- `host/inherited-*.log`: the same final compiled pin binary yields
  the same 16 inherited failures at both source roots. Its SHA/size,
  archived baseline paths and the initial 26-case comparison are saved
  in `source-comparison.json`. The binary is retained outside Git;
  this re-roots source pins, not a separately compiled baseline crate.
  Full-suite green is not claimed.
- `build/`: both mandatory Cargo checks, complete native build and
  toolchain versions. Existing warnings remain.
- `abi/`: gated five-row amendment and full 98-transition provenance.
- `tcg/`: exact QEMU argv, read-only QMP diagnostics, native image/source
  hashes and partial session. Verdict BOUND: help completes, the first
  binary cp is parsed, no next prompt in 120s. No copy/install/ELF
  execution completes; no kernel cause is assigned.

Logs normalize CRLF and trim trailing whitespace; `validation.json`
keeps both raw and saved hashes/byte/line counts. `tcg/serial.b64`
decodes to the complete raw UART bytes, including prompt whitespace
and interleaved diagnostics. Response assertions always use raw bytes.
No compiled ELF, firmware, disk image or pin binary is checked in.

Reproduce behavior after building the image:

```sh
python3 tools/run-u44-tcg.py --run-root /tmp/u44 --build-only
python3 tools/check-u44-host.py --output-dir /tmp/u44-host --elf /tmp/u44/stage/user-bye.elf
python3 tools/check-u43-host.py --output-dir /tmp/u43-carried
```

TCG uses QEMU with OVMF and the flags saved in session.json; the script
shares the tested U43 echo observer and verifies source/image hashes
before `--skip-build`. The first transfer
command precedes native execution in the prepared script.
