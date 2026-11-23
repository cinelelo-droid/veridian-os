# Native Ring-3 shell command expansion — 2026-11-23

## Scope and baseline

- Worktree: `veridian-os-agent-shell-2026-11-23`
- Branch: `agent/shell-command-expansion`
- Base commit: `8cbf93b780a727636dc5e2c29fdc61c4bae1ca94`
- Changes are uncommitted.
- Scope is limited to the native shell in `init/src/main.rs`, allocation-free
  byte-slice helpers in `init/src/shell_commands.rs`, host tests in
  `init/tests/shell_commands.rs`, and this record.
- No kernel syscall, capability, authority, or linker-script change was added.
  The copied `.shell.text` / `.rodata` organization remains in use.

## User-visible behavior

### `uname`

Prints one line:

```text
VeridianOS 0.1.0 x86_64
```

The version comes from `CARGO_PKG_VERSION` (`init` and the workspace are both
`0.1.0` at this baseline), and architecture is selected at compile time. The
formatter writes into a fixed stack buffer and performs no allocation.

### `uptime`

Reads `TelemetryData.cpu_ticks` and prints:

```text
Uptime: 123 ticks (frequency unavailable)
```

This is deliberately a raw tick count. `TelemetryData` does not expose a tick
frequency, so the shell does not convert it to seconds or milliseconds. The
kernel records `cpu_ticks` from timer interrupts; on multiprocess builds this
is not presented as a calibrated wall-clock duration.

### `clear`

The Ring-3 framebuffer console in `init/src/main.rs` handles printable bytes,
CR, LF, and backspace. Its default branch draws every other byte as a glyph
(ESC becomes `?`); it has no ANSI parser or clear/home sequence. Therefore
`clear` does **not** emit an unverified escape sequence. It emits 50 supported
CRLFs, matching the configured 1280x800 console with 8x16 glyphs, scrolling all
old rows away. The next prompt remains on the bottom row. A future console
geometry change must update `CLEAR_SCROLL_LINES`.

### Help

- `help` still lists every built-in command: `help`, `echo`, `mem`, `ps`, `cap`,
  `uname`, `uptime`, and `clear`.
- `help <command>` prints usage and a command-specific description.
- `help <name> <extra>` prints `Usage: help [command]`.
- `help <unknown>` reports that no help is available.

### Parsing, echo, and input limit

- Leading and trailing ASCII whitespace is ignored when identifying and
  dispatching a command.
- `echo` retains the payload bytes after exactly one separator. Extra leading
  payload spaces, tabs, and trailing spaces are not trimmed. A tab can separate
  `echo` from its payload.
- The command buffer remains 128 bytes. The first rejected byte prints
  `Input limit reached (128 bytes); extra keys ignored.` Further rejected bytes
  stay ignored without repeatedly printing the warning. Backspace or Enter
  resets the warning state.

## Validation performed

Toolchain: `rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`, host
`x86_64-pc-windows-msvc`.

### Passing commands

```text
cargo check -p init --target x86_64-unknown-none --locked
```

Result: `Finished dev profile`; no errors. Existing warnings remain for unused
or dead init code and the runtime `memset`/`memcpy` signatures.

```text
rustfmt --edition 2024 init/src/shell_commands.rs init/tests/shell_commands.rs
rustc --edition 2024 --test init/tests/shell_commands.rs -o target/shell_commands_host_tests.exe
./target/shell_commands_host_tests.exe --nocapture
```

Result: 8 host tests passed, 0 failed. Coverage includes command whitespace,
raw echo payload preservation, bounded `uname` and `uptime` formatting,
`u64` decimal boundaries, the 128-byte insertion boundary, command/help
coverage, and the no-ANSI clear fallback constants.

The optimized native init binary was linked with the same payload-aware flags
used by `tools/run-qemu-linux-kvm.sh`:

```text
RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" cargo build -p init --release --target x86_64-unknown-none --locked
```

Result: `Finished release profile [optimized]`; artifact at
`target/x86_64-unknown-none/release/init`. A development-profile link with the
same flags also passed. The linker script was not modified. ELF section
inspection of the release artifact measured `.shell.text` at **3,686 bytes
(1 page)** against the 10-page limit and `.rodata` at **32,544 bytes (8
pages)** against the 64-page limit.

### Blocked commands and exact limitations

```text
cargo test -p init --lib --no-run
```

Result: `error: no library targets found in package init`. Existing
`grant_sources.rs` tests live in the `no_main` binary and are not a host test
target.

```text
cargo test -p init --test shell_commands --target x86_64-pc-windows-msvc --locked
```

Result: failed before the test binary ran with `E0152: duplicate lang item in
crate core: sized`, while compiling `scopeguard` and `veridian-shared`. Two
source-built `libcore` artifacts were loaded. Retrying with
`--config 'unstable.build-std=[]'` reproduced the same duplicate-core blocker.
The dependency-free `rustc --test` command above compiled the exact same helper
and test source and ran all 8 tests successfully.

A plain `cargo build -p init --target x86_64-unknown-none --locked` also picked
up the workspace kernel linker script (`-Tkernel/linker.ld`) and failed with
`undefined symbol: __init_image_end`. This is why the successful native links
explicitly override `RUSTFLAGS` with `-Tinit/linker.ld`, matching the existing
QEMU build script.

## QEMU and runtime limitations

- `qemu-system-x86_64` was not available on `PATH`; no QEMU boot, serial smoke,
  or interactive framebuffer session was run.
- Host tests validate parsing and formatting, not console rendering, shared
  memory queue behavior, timer updates, or the visual effect of `clear`.
- `clear` is a scroll-clear for the current 50-row console, not an ANSI
  clear-and-home operation.
- `uptime` is not a wall-clock uptime and must not be interpreted as seconds.
- Runtime validation still requires booting the release init image with the
  existing kernel/bootloader/initramfs flow and entering `uname`, `uptime`,
  `help uname`, `clear`, whitespace-padded commands, an echo payload with
  trailing spaces, and a command longer than 128 bytes.
