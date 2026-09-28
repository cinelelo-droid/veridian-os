# USER-ELF-ARGS — the first argv/envp consumer (feat/user-elf-args)

Track U's RUNV transport has been complete end-to-end for a while:
the shell's `run` stages argv[0]=name + tokens (and, since
shell-envp-r1, envp from the export-marked SHELL_VAR slots), the pm
door carries them over SPAWN_OP_RUNV `0x7B` + SPAWN_OP_ARG `0x7C`
within the contract bounds (argv ≤ 8, envp ≤ 8, 32 bytes each), and
pm's loader stamps the staged `DdenvArgs` into the spawned domain's
DDENV page (`env.args = *a`). What nothing did was *read* them —
argv/envp were staged, delivered, and dropped unread. This lane lands
the first consumer: `user/echo`.

## What echo does

`user/echo` is a claims-free spawned program on the standard
`userland_rt::domain_entry!()` trampoline. Its `rust_entry`:

1. Captures the entry-RDI page (`entry_rdi()` — the trampoline's first
   instruction stores `rdi` into `ENTRY_RDI`, then `call`s the entry
   per corr/userland-rt-r1's ≡8 SysV convention) and requires it to be
   `DDENV_MAP_VADDR` and equal to `thread_arg0()` — the
   not-a-domain-spawn arm fails visible (`ECHO_RDI_MISMATCH`).
2. Corroborates the spawn env is claims-free
   (`corroborate_ddenv_zero`) and opens the args block with
   `ddenv_args(rdi)` — the v3 page-header + `DDENV_ARGS_MAGIC`/
   `DDENV_ARGS_VERSION` gates make a missing block fail loud
   (`FAIL reason=no-args-block`), never silently echo nothing.
   A valid block with `argc=0` fails separately with
   `FAIL reason=no-argv` and exits nonzero.
3. Prints `[ECHO] argv[0]=<name> argc=<n>`, then every `argv[i]`,
   `envc`, and every `env[i]` through SYS_PRINT.
4. Exits `argc` (bounded by `SPAWN_ARGV_MAX`) — the `run bye 7`
   readback convention.

## Observability under the claimed-COM1 profile

`SYS_PRINT` diverts to the kernel's 8192-byte held ring once console
claims COM1 (`[uart] claimed by …`), so on the default TCG profile the
`[ECHO]` lines are held-ring evidence — the same class as every
`[BYE]`/`[FETCH]` marker. The wire-visible argv proof is the exit
verdict: `run echo a b` produces `spawned echo pid=N state=live` then
`wait pid=N exited code=3` — the child's own count of its delivered
argv, carried back by `spawn_wait`'s STATUS poll. An argc of 0 or a
dropped ARG transport would exit a different code, so the readback
fails loud. On unclaimed profiles the `[ECHO] argv[0]=echo argc=3`
line is on the wire directly.

## Live evidence

COM1 observability moved since the u-corr2 runner's committed log:
a-wave4-corr's `allowed_io_ranges` claim re-derivation means the
console domain's COM1 ioport claim now flips `UART_CLAIMED` under
every profile, `blk-conf-profile` included — `[uart] claimed by 17`
at ~line 465 of this lane's run. The u-corr2 runner's own gate
markers are SYS_PRINT — including the `[CONSOLE] irq4 armed` line
that triggers its LF feed to the console evidence client — so its
injection choreography starves at this base (the boot parks on the
un-fed READ-poll epoch; pre-existing runner drift, not a guest
wedge — `check-boot-smoke.sh` PASSes in claimed mode on the same
tree). The lane's step-9b leg therefore asserts only what the
claimed profile puts on the wire: `export ECHO_V=lit` arms one envp
slot, `run echo a b` is answered by `spawned echo pid=N state=live`
+ `wait pid=N exited code=3`, and `run echo` by `exited code=1`
(CHAIN_Q) — the `[ECHO]` program prints stay in the held ring like
every `[BYE]`/`[PMPROBE]` marker. `user-echo.elf` rides the
runner's pool-program staging loop like every `user-<name>.elf`
member.

The committed live evidence is a focused claimed-profile boot over
the check-boot-smoke ESP (`kernel/logs/track-u-elf-args/logs/
track-u-echo.serial.log`): the echo leg is typed over the console
door and the serial log records `spawned echo pid=8 state=live` +
`wait pid=8 exited code=3` for `run echo a b`, `spawned echo
pid=9 state=live` + `wait pid=9 exited code=1` for `run echo`, and
the `quit` park.

## Pins

`kernel/tests/r01a-host/src/r_user_elf_args.rs` (+ `pub mod
r_user_elf_args;` at lib.rs END; MODS/ROWS admitted sorted) pins:

* the pack-read code path in the template — `ddenv_args(rdi)`,
  `args.arg(i)`/`args.env(i)` iteration, the `argv[0]=`/`argc=`/`envc=`
  markers, and the `exit(argc)` readback bounded by `SPAWN_ARGV_MAX`;
* the trampoline entry-ABI contract — `ENTRY_RDI` capture as
  `_start`'s first instruction, `call {entry}` (a `jmp {entry}`
  regression fails the pin), and `ddenv_args`' magic+version gates;
* delivery end-to-end — the RUNV/ARG op alphabet and bounds, pm's
  `env.args = *a` stamp, and the shell's `spawn_runv` staging;
* the wiring — manifest member (`name/elf/package/run`), the
  workspace member, the crate dep stack;
* a new `expected_count` central-table key for the template's LoC
  (ADD-key convention — zero `||` disjuncts, census held at 17).

## Re-aims

`Re-aim (user-elf-args)` marked: lib.rs ×4 (MODS/ROWS sorted inserts
+ END decl block + new expected_count key); `users` 91→92 in
r_audit_merge4 + r_audit_merge10 + r_audit_merge11 and the absorbed
`"users, 92"` needle in r_rev_door_3_l1_1 (read by merge10/merge11);
TRACK-U `| `-row census 414→415 in r_audit_merge10 + r_audit_merge11.

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
kernel/tests/r01a-host/Cargo.toml` (host suite) + `bash
tools/check-abi-freeze.sh` + `cargo check -p veridian-kernel
--target x86_64-unknown-none` ×4 profiles + scoped crates
(shared/shell/userland_rt/pm/user/echo et al) + crate tests —
verbatim tails in `kernel/logs/solo-integration/user-elf-args.cmd.txt`.
Branch `feat/user-elf-args` only, NO base merge.
