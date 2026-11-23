# Live native shell telemetry

Date: 2026-11-23. Branch: `feat/five-agent-system-refresh-2026-11-23`.
Base: `eaf2de5c4090e3a2f6530abcdc85f242dc9c3e8a`.

## Behavior

`ps` no longer prints a hard-coded thread list. It invokes
`SYS_THREAD_SNAPSHOT` (50), validates the versioned ABI and renders up to 32
live entries with TID, priority, scheduler state and a sanitized name. If more
threads exist, the shell prints the omitted count.

The syscall requires only a user output pointer. It scans scheduler slots one
at a time, skips placeholder, inactive and dying threads, and copies a fully
initialized fixed-size structure through the existing validated user-copy
helper. The snapshot is intentionally non-atomic across slots; it is telemetry,
not a scheduling or authority primitive. No capability, pointer, register or
IPC state is exposed.

## Validation

Host ABI tests cover size/alignment/offsets, bounded capacity, name truncation,
control-character sanitization and zero-initialization. Shell helper tests
cover every scheduler-state label, the unknown-state fallback and rejection of
control characters or malformed name padding. The complete gate passed with
**977 host tests, 19 doctests, 11 shell tests, 3 command-history tests and
19 KV tests**, plus all freestanding builds. The optimized init link passed;
ELF inspection measured
`.shell.text` at 6,566 bytes (2 pages, limit 10) and `.rodata` at 32,888 bytes
(9 pages, limit 64).

The GitHub Actions run for the preceding commit failed in 3 seconds with zero
steps, no runner name and no retrievable job log (`BlobNotFound`), so it is
classified as runner-startup infrastructure failure rather than a code result.

### Command history

`history` lists up to eight recent non-empty commands, newest first. The shell
records a command after execution, ignores whitespace-only input and consecutive
duplicates, truncates stored commands to the existing 128-byte input capacity,
and uses a fixed 1 KiB stack buffer with no heap allocation.

Three standalone host tests cover empty/duplicate handling, ring-buffer order
and wraparound, truncation and corruption resistance.

### Physical memory statistics

`pmem` invokes `SYS_PMM_STAT` (51) and validates its fixed 32-byte, versioned
`PmmStatAbi` before formatting total and free managed 4 KiB frames as whole MiB.
The kernel reads both counters under one short PMM lock, releases it before the
validated user copy, and exposes no addresses or allocator controls. The shell
rejects malformed metadata and `free_frames > total_frames`; formatting uses a
fixed 128-byte buffer without allocation.

## Limitations

- No QEMU/hardware boot was performed, so live copyout and console rendering
  remain runtime-gated for both `ps` and `pmem`.
- The snapshot is bounded to 32 entries and may change between slots while the
  scan is in progress.
- Names are truncated to 23 bytes and non-printable ASCII bytes become `?`.
