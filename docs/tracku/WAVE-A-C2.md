# WAVE-A-C2 — twin payloads out of init

Lane `feat/wave-a-c2` · commit `wave-a-c2: ×N` · base `7b45894b`
(`hoplite/parion-f1e092d0` tip).

Step 2 of `docs/plans/WAVE-A-INIT-SLIM-MAP.md` §6 (PLAN-TRACKU-NEXT §4
ruling 1 → (c)): the in-image test twin payloads move out of
`init/src/main.rs` into the `bootcheck` crate landed by A-c1.

## What moved

The four payload sections plus their shared helpers — **1,642 lines**
out of `init/src/main.rs` (6156 → 4514), re-created verbatim in five
sibling modules under `bootcheck/src/` (flat layout deliberately
preserves the `../../kernel/src/font8x16.raw` include path):

| file | moved items (original line ranges) |
|------|------------------------------------|
| `bootcheck/src/payload_common.rs` | `AtomicVolatileU64`, `asm_{read,write}_{u64,u32,u8}`, `ShmemQueue`, `SharedBuffer`, `KbSharedBuffer` (3716–3845) |
| `bootcheck/src/payload_echo.rs` | `.echo_srv.text*` block: `ECHO_SRV_PAYLOAD_START/END`, `ECHO_SRV_ONLINE`, `echo_srv_*` syscall shims, **`memset`/`memcpy` no-mangle shims**, `echo_server_main/entry`, `echo_*_addr` sym fns (677–1019, 1093–1095) + the twin's protocol consts (`ECHO_LABEL`/`ECHO_NEG_LABEL`/`ECHO_SERVICE_*`/`R01B3_REQ_LABEL`/`R01B3_RESP_LABEL_BASE`, values byte-identical to init's copies) |
| `bootcheck/src/payload_shmem.rs` | `.shmem_srv.text*` block incl. `shmem_push`/`shmem_pop` (1097–1239, 3847–3883) |
| `bootcheck/src/payload_console.rs` | `.console_srv.text*` block incl. `font8x16.raw` include_bytes, `con_srv_online_ptr`, `console_draw_glyph`, `console_scroll`, `console_server_main/entry` + 3 `console_*_addr` sym fns (4560–4991, 5466–5506) |
| `bootcheck/src/payload_shell.rs` | `.shell.text*` block incl. `shell_online_ptr`, `execute_command`, `shell_main/entry` + 3 `shell_*_addr` sym fns (4993–5464, 5508–5548) |

`bootcheck/src/lib.rs` is a new `#![no_std]` lib root; all five modules
are gated `#[cfg(feature = "payloads")]` and `init/Cargo.toml` is the
only edge enabling it (`bootcheck = { path = "../bootcheck", features
= ["payloads"] }`). The `bootcheck` driver binary never enables the
feature, so `bootcheck.elf` is unchanged from the A-c1 skeleton — and
the lib's no-mangle `memset`/`memcpy` can never collide with
`userland_rt`'s (which the driver *does* link).

`init/src/main.rs` gains exactly five lines —
`use bootcheck::payload_common::{...}`-style globs, one per module —
so every staging call site (`echo_payload_start_addr()`,
`shmem_push(...)`, `(*kb_shmem).queue`, …) resolves under its original
unqualified name. `init/src/runtime.rs` loses the two consts that were
payload-only (`ECHO_NEG_LABEL`, `ECHO_SERVICE_NEGATIVE_PROBE_CPTR` —
now defined next to the echo twin, identical values; `CPTR_FAULT_ENDPOINT`
stays put and the payload references the literal `13`).

The **registry twin is untouched** — `.registry_srv.text` stays in
`init/src/registry_srv.rs` (the map retires it with the probe in a
later step).

## Zero behavior change — evidence

`#[link_section]` travels with the items, so the sections still land
inside `init.elf` where `init/linker.ld` collects them and the same
staging door copies them into the managed threads' vspaces.

Built `init.elf` pre/post move (same rustflags as `tools/release.sh`):

- Section table identical: `.echo_srv.text`@0x535000,
  `.shmem_srv.text`@0x537000, `.console_srv.text`@0x538000,
  `.shell.text`@0x53b000 — same vaddr/file-offset/size in both ELFs;
  every other alloc section identical too.
- All payload symbols at identical addresses (`echo_server_entry`
  0x535610, `shmem_server_entry` 0x537590, `console_server_entry`
  0x539a80, `shell_entry` 0x53c520, `memset` 0x535660, `memcpy`
  0x535620, all `*_PAYLOAD_START/END` markers).
- Serial markers byte-identical inside the sections:
  `[echo-srv] online\n`, `[shmem-srv] online\n`,
  `[console-srv] TTY online\n`, `[shell] online\n`, both `CON_ERR_*`
  strings, `veridian> ` etc.
- Section bytes differ only in embedded immediates (rip-relative
  targets, frame offsets) from CGU/object-order variance inherent to
  the crate boundary — no instruction or string content changed.
  (`.debug_*` sections differ by design: `file!()`/panic metadata now
  names `bootcheck/src/payload_*.rs`.)

## Marker map

| consumer | marker | producer |
|----------|--------|----------|
| gauntlet echo leg | `[echo-srv] online` | `payload_echo::ECHO_SRV_ONLINE` |
| shmem leg | `[shmem-srv] online` | `payload_shmem::SHMEM_SRV_ONLINE` |
| console leg | `[console-srv] TTY online` | `payload_console::CON_SRV_ONLINE` |
| shell leg | `[shell] online`, `veridian> ` | `payload_shell::SHELL_ONLINE` / `execute_command` |
| init staging | `echo_/shmem_/console_/shell_*_addr()` + `*_ONLINE` statics | `bootcheck::payload_*` (pub) |
| kbd/shmem legs | `shmem_push`/`shmem_pop`, `SharedBuffer`, `KbSharedBuffer`, `asm_*` | `bootcheck::payload_common` / `payload_shmem` (pub) |

## Pins

`r_wave_a_c2` (lib surface, init-side absence, staging-spine presence,
payload-module contents, registry untouched, census via
`expected_count("init/src/main.rs")`, bookkeeping + re-aim census).

Re-aims (all marked `Re-aim (wave-a-c2)`):
- `r28_7` — `echo_srv_recv_word` asm-discipline site now read from
  `bootcheck/src/payload_echo.rs`.
- `r_audit_door1` — `init/src/main.rs` LoC cell 6156 →
  `expected_count("init/src/main.rs")` (4514).
- `r_wave_a_c1` — `init_unchanged_except_packing` admits main.rs's
  five `use bootcheck::payload_*::*;` lines (count 5, nothing else).
- `r_class_audit1`/`r_class_audit2` — `SCOPE` gains `"bootcheck"`
  (census stays live over the moved code; `u64::MAX` stays 1197:
  332 init + 6 bootcheck).
- `lib.rs` — MODS/ROWS sorted inserts, `expected_count` key,
  `pub mod r_wave_a_c2;` at END.

## Gates

Verbatim tails in `kernel/logs/solo-integration/wave_a_c2.cmd.txt`.
