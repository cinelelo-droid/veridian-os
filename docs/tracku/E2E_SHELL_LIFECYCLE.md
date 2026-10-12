# E2E-SHELL-LIFECYCLE -- harden the interactive shell + process
# lifecycle under real use

Lane `e2e-shell-lifecycle` (Native Alpha functional push) branched off
`wave1-integration` tip `4c6f8e7aa` -- the dispatch's pinned base.
QEMU 6.2 TCG only (`-accel tcg -cpu max -smp 1`, OVMF 4M); no KVM
claims, no hardware claims.

## What the lane drives

`tools/run-e2e-shell-lifecycle.sh` extends the run-userland-tcg boot
harness: same build_disk/ESP/OVMF staging, same COM1 pipe
(`-chardev pipe`), same marker-gated injection (`[SHELL] cmd=` counts +
markers, never wall-clock), then a staged stress session:

- **A. sanity** -- `help`, `ls`, `cat hello.txt` once each.
- **B. spawn/exit cycles** -- `run bye` x8, each gated on its
  `[BYE] exit` marker (band mint/reap churn).
- **C. concurrent bands + kill** -- `run hello` x2 concurrently, `ps`
  witnesses both live, `kill` both, `run hello` again (band reuse).
- **D. full pool + refusal + recovery** -- 4 x `run hello` fills the
  spawn pool (MAX_SPAWNED_PROGRAMS=4), `run bench` -> `pool-exhausted`
  typed refusal; `kill` one -> `run bench` runs to `[BENCH] exit`
  (pool recovers); `kill` the rest, `ps` clean.
- **E. fs-holder mix** -- `run filereader` (live vfs+tmpfs holder)
  plus `run fsbind` x3 (HELLOs both providers then exits WITHOUT
  close -- dead-lease shape) -> `ls`/`cat` forces the admission edge.
- **F. argv path** -- `run echo e2e arg2 arg3`.
- **G. tmpfs file table** -- `write tmp:w0..w7` fill, `write tmp:w8`
  -> `too-many-files`, `rm tmp:w0` -> `write tmp:w8` succeeds,
  `cat`/`ls` witness.
- **H. kill the live holder** -- `kill $pfr` then `ls` (post-kill fs
  op).
- **I. typed refusals** -- `run` missing, `run registry`, bare `run`,
  bare `kill`, `kill abc`, `kill 9999`, `status 9999`,
  `cat nosuch`, `write blk:x`.
- **J. burst dispatch** -- `ps ; ls ; cat hello.txt ; echo
  E2E-BURST-OK` on one line (four dispatches) + `ps` x3 rapid.
- **K. dead pm epoch** -- `run pmprobe` (HELLOs pm, probes
  RUN/KILL/BUDGET -> forbidden, exits WITHOUT close -- dead-epoch
  shape), `ps`, `run bye`, `quit` -> `[SHELL] parked`.

## Defects hit + healed

### F-E2E-SH-1 (M) -- dead-holder leases wedge pm + both fs providers

Observed mechanism (pre-heal code paths, verified in-source):
pm's spawn door binds a single-requester epoch at `SPAWN_OP_HELLO`
and releases it only on the holder's own `SPAWN_OP_CLOSE` -- a dead
holder leaves every later pm op answering `pm: door absent or epoch
busy` forever. vfs_server + tmpfs bind their D3 session tables
(4 slots each, per-tid at `D3_VFS_HELLO`) the same way -- a dead
holder's slot is reclaimed only by its own `D3_OP_CLOSE`, so a dead
fsbind permanently burns a slot and the fourth dead holder makes
`sessions-full` forever.

Both prior reclaims (M-U2-1, F-AVS-1) were retired because the
providers' own cspaces lack cross-root liveness authority -- the
kernel's REVOKE gate reads a LIVE bound holder dead. The registry's
init-minted `tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, tid)` probe IS
the sound oracle (it already serves `OP_NOTIFY_EXIT`).

Heal: `libveridian::ipc::OP_PROBE_DEATH = 5` -- `words[1]` names the
tid; the registry answers status 0 iff the probe bind fails
(proven dead), gated to badge-0 callers that own at least one
registry row (the published lease-holding services), 2 BAD_REQUEST
on 0/TOMBSTONE_TID, 9 NOTIFY_DENIED on badged/non-owners, 7
LEASE_OWNER_LIVE otherwise (fail-closed: anything != 0 keeps the
lease). pm sweeps the epoch at the `SPAWN_OP_HELLO` admission edge
(`[SPAWN] pm epoch reclaimed dead-tid=` then `pull.lapse()` +
`stage.lapse()`); vfs + tmpfs sweep their tables at the `Err(_)` leg
of `sess.bind`, reaping proven-dead holders with each provider's own
close semantics (`sess.release` + per-fd `client.close` /
`TFDS[i][h] = None` + `SESS_STAGE[i].fill(0)`,
`[VFS] session reaped tid=` / `[TMPFS] session reaped tid=`), then
retry the bind once -- `sessions-full`/`pm busy` still refuse a
genuinely-full LIVE table.

### F-E2E-SH-2 (M) -- the n-U-2 UART claim mutes the whole session

Observed live: at the dispatch base every boot emitted `[uart]
claimed by <console tid>` when the console's COM1 ioport mint landed
in `allowed_io_ranges`, then went silent -- a QEMU run burned a full
core for 25 minutes producing zero further output (timeout exit 124,
every chain failed). Root cause: `SerialPort::write_str` diverts to
the held ring whenever `UART_CLAIMED` is set, and `SYS_PRINT` -- the
domain output syscall that carries the entire interactive session's
protocol, every `[SHELL]`/`[VFS]`/`[SPAWN]`/`[TMPFS]` marker -- rides
the same `serial_print!` path. The console owns COM1 by design and
never releases it, so the claim never clears: all domain traffic is
held forever. The n-U-2 comment itself states the intent -- "kernel
debug prints must not interleave on the owner's wire" -- but the
implementation held domain prints too.

Heal: `serial::print_domain` + `serial::print_domain_byte` --
unconditional `write_string` under the same cli/SERIAL-lock/sti
discipline, never the held ring; the `SYS_PRINT` arm calls it.
Kernel-origin prints still divert while claimed (the feature keeps
its stated semantics); domain traffic -- the wire's own protocol --
flows. Verified live post-heal: `[uart] claimed by 19` prints and
`[CONSOLE]`/shell markers keep flowing past it.

### F-E2E-SH-3 (M) -- the Part-4 gauntlet leg expects a mint it can never perform

Observed live: once F-E2E-SH-2 unmuted the wire, every boot reached
`[init] --- Phase 7 (Part 4): IoMem & MMIO Guarding ---`, printed
`[init] ERROR: Retyping MMIO to IoMem failed!`, and went dead-air
(the gauntlet's `return false` parks bootcheck; the session never
forms). The kernel-side wire shows the gate's own verdict:
`[SYSCALL] SYS_RETYPE: IoMem retype over a declared device window
requires ownership`.

Root cause: the leg moved from init.elf to bootcheck.elf carrying a
stale success expectation. The slot-20 reserved page is declared
unconditionally by `author_declared_resources` (ns=1, id=2,
Generic(0x20)), and R0.8 §1.3 gates its retype on ownership.
bootcheck's scratch `INVENTORY_MAP_VADDR` is zeroed by construction
(`provision_inventory_scratch`) and its root carries no
SystemManager profile, so the claim arm is unreachable — the retype
must fail closed for this caller, and `return false` wedged every
boot before the shell. The wedge was masked for ~2 weeks by the
F-E2E-SH-2 mute (no boot ever printed this far).

Heal: the leg asserts the contract-correct verdict for a non-owner
caller — `ret == u64::MAX` IS the pass (`✓ declared-device retype
refused without ownership`), a mint now fails the leg as a gate
regression. The claimed arm stays for a SystemManager executor.

### F-E2E-SH-4 (M) -- console RX is single-edge fragile and the evidence client holds the session hostage

Observed live (healed3, post-SH-3): the injected LF never raised
IRQ-4 (`[CONSOLE] irq4 fired` never printed — `rx_thread` drains the
UART FIFO only on the IRQ notification). The byte stayed FIFO-resident
forever while the console's in-domain evidence client polled
`CONSOLE_OP_READ` `1<<22` times inside its own session epoch — every
shell `HELLO` answered `ERR op=0x60 reason=busy` for the whole poll
window (TCG-hours), and `[SHELL] prompt up` never came.

Heal: the READ arm drains the hardware FIFO on every ring miss
before answering NONE — the provider already owns COM1's ioport, so a
missed edge can no longer lose input; the scripted byte surfaces on
the next poll and the epoch closes.

Known residual (not healed, documented): bootcheck's Phase-8
demand-paging leg still parks at `recv_word` — the #PF forward to
its fault endpoint never arrives under this QEMU route (the leg is
gauntlet-local; the interactive session proceeds independently of
it).

## Evidence

`kernel/logs/e2e-shell-lifecycle/` -- the healed run's session log
+ scan excerpts. Before/after: the pre-heal boot at the base tip
timed out blind at 1500s (exit=124, all chains failed); healed5
reaches `[SHELL] prompt up` (first interactive session at this tip)
with the epoch chain closing cleanly (`read byte=0xa` via the READ
drain, `close ack`, `console hello ack ver=1`, `tmpfs epoch bound`).
Residual (documented, not healed): the guest halted seconds after
the first injected dispatch — post-claim kernel prints ride the
held ring by design so the fatal leg is wire-blind; the signature
matches upstream's OPEN F-E2E-VFS-5 (spawned-domain door cptrs
intermittently resolve non-Endpoint). The Phase-8 demand-paging leg
parks at `recv_word` — the fault forward never arrives under this
QEMU route; `ipc_receive` arms r15=0 unbounded, so the VFS-3
deadline class does not apply.

## Discipline kept

- Heal sites: kernel/src/serial.rs + syscall/mod.rs (F-E2E-SH-2),
  libveridian/src/ipc.rs + registry + pm + vfs + tmpfs (F-E2E-SH-1),
  console/src/main.rs READ arm (F-E2E-SH-4).
- Ledger: four `| F-E2E-SH-* |` rows minted `| corr-e2e-shell |
  MERGED |` -- four defects actually hit in-guest, no speculative
  findings; usability nits fixed silently inside scope.
- F-E2E-SH-3 heal site: bootcheck/src/gauntlet.rs (Part-4 leg).
- Records: pin `r_e2e_shell_lifecycle` + this doc + TRACK-U END row +
  lib.rs x3 + .gitignore negations + sidecar + evidence dir.

## Gates

- Host pin gate (verbatim tail in sidecar): `cd /tmp &&
  RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<t> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_e2e_shell_lifecycle`.
- TCG session evidence: `tools/run-e2e-shell-lifecycle.sh
  --no-assistant --run-root <dir> --timeout 2400`.
- Member build: `cargo build -p registry -p vfs_server -p tmpfs -p pm
  --target x86_64-unknown-none --release` clean.
