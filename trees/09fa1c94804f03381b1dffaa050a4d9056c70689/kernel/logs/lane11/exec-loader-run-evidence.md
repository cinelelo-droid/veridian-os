# Lane-11 exec loader — `run <prog>` runtime spawn evidence

Branch: `lane/11-exec-loader` @ merge `77769e3` (integration/native-alpha
a5ab656 folded in) + mint fixup + gate fix.

## Verb survey (task item 1)

Full process-construction vocabulary already exposed — **no new kernel
arms needed**:

| Step | Verb | Site |
|---|---|---|
| cap storage | `SYS_RETYPE` (CNode radix-6) | `runtime.rs::retype_cnode_into` |
| address space | `SYS_VSPACE_CREATE` → PML4 phys (registered in `CREATED_VSPACES`) | `runtime.rs::vspace_create` |
| page staging | `SYS_FRAME_MAP` @ `SCRATCH_VADDR` (0x7000_0000_0000, init VSpace) | `loader.rs::map_elf_image` |
| child map | `SYS_VSPACE_MAP_FRAME` (per PT_LOAD page + 4 stack pages) | `runtime.rs::vspace_map_frame` |
| cap injection | `SYS_CNODE_MINT` (self TCB W, registry W, own ep RW\|GRANT, scratch RW\|G\|V) | `runtime.rs::cnode_mint` |
| thread | `SYS_TCB_CREATE` → `SYS_TCB_CONFIGURE` (entry/sp/vspace/cspace) → `SYS_TCB_SET_PRIORITY` → `SYS_TCB_START` | `runtime.rs::tcb_*` |
| IPC | `SYS_CALL` (shell→exec), `SYS_RECV`/`SYS_REPLY_RECV` (server) | `libveridian::syscalls` |

Loadable ELFs live in the **initramfs tar** (`initramfs_ptr`/`size` args to
`_start`, kernel-mapped into init's VSpace for life); `exec.rs` stashes the
range in atomics before the boot spawn sequence consumes it. lane02's VFS
is a separate userspace server — not the source for `run`.

## Exec path (task items 2+3)

```
veridian> run hello
  shell (.shell.text): name validate → pack words[1..7] → SYS_CALL slot 12
    rsi=EXEC_CMD_RUN rdx=EXEC_REQ_LABEL r10=7 r8=name* r15=20s deadline
  kernel SYS_CALL: copy_from_user name words → deliver to exec ep →
    wake exec server (init VSpace managed thread, TCB 143)
  exec_server_entry: unpack_name_words (label/len/cmd/name checks)
    → exec_name: tar find "<name>.elf"
    → exec_elf: ElfImage::parse (canonical USER_SPACE_LIMIT bounds)
      → preflight pages ≤ 16-frame child window
      → claim bank window 1100+24*idx (4 windows, never recycled)
      → VSPACE_CREATE → retype CNode/TCB/Endpoint/scratch
      → mint child cap set → map_elf_image → 4-page stack
      → TCB_CREATE/CONFIGURE(0x400000, 0x7FFF_FFFF_0000, new vs/cs)/START
    → SYS_REPLY_RECV: word0 = tid | EXEC_REPLY_ERR_BIT|code
  shell: decode → "run: 'hello' spawned tid=N" / "run: '<n>' <err-text>"
```

Init root slots: exec service 142-147 (gap 141→170), child bank
1100-1195 (gap: con rodata ends 1094, test-registry rodata at 1200).
Exec server stack: 4 pages @ 0x6B00_0000_0000 (between test-frame
0x6100_* and scratch 0x7000_* windows), TCB_CONFIGURE keeps init
VSpace/CSpace (registered at load — `loader/mod.rs:190`).

## Serial evidence — PASS (2026-10-15, qemu TCG -m 256M -smp 4)

`tools/ci-boot-smoke.ps1 -ScriptedShell` — 13/13 ordered markers,
9/9 shell steps, boot 22.6 s. Full log: `exec-loader-run.serial.txt`.

- Boot: `[exec] server online` (l.211); agents spawned after mint fixup
  (`[INIT] agent registry spawned` l.124, llm l.143, vision l.200).
- `cap` lists `Slot 12: Exec Service Endpoint` (l.405) — WRITE-only mint.
- `run hello` → `[VMM] Created new VSpace: PML4 0xaa16000` +
  `[SCHED] Created managed user thread idx=16` +
  `[exec] run 'hello': spawned tid=33` + `[hello] exec-loader child
  alive, tid=33` (child's own SYS_THREAD_ID — cap-mediated, not canned) +
  `[hello] parked - exec spawn path verified` + `run: 'hello' spawned
  tid=33` + fresh prompt (l.408-417).
- Second `run hello` → new VSpace 0xaa1e000, idx=17, `tid=35` — fresh
  bank window each run, repeatable (l.419-430).
- `run ..` → `run: invalid program name` — client-side reject, no
  `[exec]` round-trip (l.452-455).
- `run nosuch` → `[exec] run 'nosuch': error code=4` +
  `run: 'nosuch' not found` — server-side EXEC_ERR_NOT_FOUND (l.462-466).
- Init survives: prompt returns after every step; selftests continue.

## Merge fixups applied on this branch

1. `init/src/loader.rs` + `init/src/exec.rs`: `0xFFFF_FFFF` scratch-frame
   mint rights → `RW|GRANT|REVOKE`. sec-lane15's SYS_CNODE_MINT unknown-
   bits reject (`mod.rs:1985`) made the all-bits idiom fail closed —
   on the merged tree registry spawn died at "failed to inject scratch
   frame" and llm/vision were skipped. Found by this gate run.
2. `tools/ci-boot-smoke.ps1`: unhandled-fault reject alternative now
   requires a complete line `(?=\r?\n)` — mid-flush reads of the
   intentional `[FAULT] ... thread N parked` line raced the park
   lookahead (observed as FATAL_MARKER on a partial line).

## Host tests

- `init/tests/exec-loader-host`: 25/25 — 17 elfplan + 8 new execproto
  (name charset/traversal, `.elf` suffixing, pack/unpack roundtrip,
  protocol-deviation rejects, reply-errbit decode, bank-window bounds
  1100..1200, required-pages arithmetic).
- `kernel/tests/r01a-host`: 1534 pass + 19 compile-fail doctests
  (`RUST_MIN_STACK=33554432`, `--test-threads=1`, neutral cwd). No new
  kernel arms added, so no new shared-state arms to test; execproto
  carries the lane's new-logic coverage. `test_sync` not needed (pure
  functions).
- `cargo check -p veridian-kernel -p init --target x86_64-unknown-none`:
  green (default features, r01c2-runtime, and no-default-features).
