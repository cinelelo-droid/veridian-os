# e2e-userland-services — sustained service-domain + IPC exercise

Functional-development lane over `wave1-integration` (tip `b902f8b92`).
The mission: push real usage at the init/spawned service domains, the
IPC surface and the assist pipeline — every roster member ≥2×, repeat
inference, spawn storm to the pool bound, registry lookups of dead and
nonexistent services, mid-request kills, respawn, IPC bursts — and heal
what breaks.

## Runner re-key (claimed-COM1 reality)

`tools/run-userland-tcg.sh` previously waited on `[X]`/`[SHELL] cmd=`
markers that post-claim live only in the kernel's ring-held UART buffer
— invisible on the wire — so the runner could never advance. The runner
is now re-keyed to the **door-receipt family** the console provider
delivers on the real wire:

- `U3WIRE` → evidence-client banner; `veridian> ` → shell prompt.
- `spawned <name> pid=N` (one per successful `run`), then exactly one
  `wait pid=N exited code=K` / `wait pid=N running` verdict.
- `killed pid=N` for `kill`, typed refusals (`no-such-program`,
  `pool-exhausted`, `not-spawned`, `no-such-pid`, `already-exited`,
  `not-found`, `read-only`), `pid N live <name>` rows and
  `bands used=L/4` from `ps`.
- `cmd_count` = `veridian> ` occurrences − 1 (first prompt unsolicited).
- `run_pid <log> <name> <occ>` parses the Nth `spawned <name> pid=N` —
  never `tail` on `pid=` (matches `wait pid=` too).
- QEMU runs backgrounded under a watchdog: injector-finished → SIGTERM
  (status 143 accepted); deadline → 124, the designed exit.

Sustained legs scripted: `run fetch ×3`, `run bench`, `run ask ×3`,
shell `ask` ×2 back-to-back (inference repeatability), `run echo` +
`run bye` argv/code legs, `run bulkread` (epoch work), `run hello`
storm to `bands used=4/4` + two `pool-exhausted` refusals, `ps` census,
three parked-band kills + one busy kill (reap), respawn (`filereader`),
`status`/`kill` refusal legs (`not-spawned`, `no-such-pid`,
`already-exited`), a 5-leg IPC burst, `quit`.

## Findings

| id | status | defect | site |
|----|--------|--------|------|
| F-E2E-SVC-1 | HEALED | `ipc_deadline_after(0)` stamped an already-lapsed instant — every zero-budget call/recv (vfs/assistant NEXT pulls, all door `recv_out(_,0)` polls) was born dead → vfs mount parked → `vfs` never registered → boot wedge | `libveridian/src/syscalls.rs` |
| F-E2E-SVC-2 | HEALED | `reap_dead_bound_interrupts` callers masked the dead line unconditionally — `BOUND_INTERRUPTS` is per-binding; a shared line under a surviving binding was left armed-but-never-firing | `kernel/src/syscall/{abi,mod}.rs` |
| F-E2E-SVC-3 | HEALED | Post-claim IRQ4 never delivers: `irq4 bound`+`armed` print, the injected byte never yields `irq4 fired`/`rx drained`; the evidence client holds the console epoch in its READ poll → every later `CONSOLE_OP_HELLO` gets `reason=busy` → `veridian> ` unreachable. `check-boot-smoke.sh` wedges identically at tip — platform regression. See evidence trail below. | `kernel/src/cap/space.rs` (`cap_usable`) + `init/src/loader.rs` + `tools/run-userland-tcg.sh` |
| F-E2E-SVC-4 | OPEN | Multi-push `SPAWN_OP_ARG` frames arrive at the pm spawn door with `words[0]` corrupted to a live syscall number (29=`SYS_VSPACE_CREATE`, 31=`SYS_IOPORT_ENABLE` observed): the armed epoch's second+ `ipc_call` request is delivered as an unknown op, answered `SPAWN_ERR_UNKNOWN_OP` -- `run <name> <args>` prints `unknown-op` and `check-boot-smoke.sh`'s `run bye 7` gate can never pass. Regression proven: committed logs show `run bye 7 -> spawned bye pid=8 / wait pid=8 exited code=7` and `run echo a b -> spawned` at `eb06d217b`/`d0b7d7840` (2026-09-28), while `kernel/logs/e2e-vfs-storage/track-u7-userland-tcg.log` (`0df461250`, 2026-10-12) already shows `run echo: unknown-op` -- the break landed between them. Client side proven clean (`spawn_runv` writes `amsg.words[0]=0x7C`, `ipc_call` maps `rsi=words[0]` verbatim, words[1..] travel via the r8 copy); pm-side instrumented replies decoded the delivered record as a phantom: `info.length=0` (the `MessageRegisters::empty()` stamp no real sender writes), `sender_tid` naming a thread that never staged `ipc_message`, `words[0]` = a live foreign syscall number -- a stale/spliced send-queue node delivered on the `SYS_REPLY_RECV` chain, not a door-classification defect and not a mangled cptr. See detail below. | `kernel/src/ipc/endpoint.rs` (send/receive/pop_send) + `kernel/src/syscall/mod.rs` (`SYS_REPLY_RECV` chained `next_msg`) -- unrooted |

### F-E2E-SVC-1 detail

Commit `240cc1078` (ipc-fase5) re-keyed R15 to an absolute instant on
`sched_now_us` and converted every door through
`ipc_deadline_after(budget)` = `sched_now_us() + budget`. For
`budget == 0` that stamps `now` — an already-lapsed instant — while the
ABI keeps `r15 = 0` as the unarmed/forever sentinel. Kernel-side,
`arm_ipc_timeout` computes `deadline_remaining(deadline, now)` = 0 →
`IPC_TIMEOUT_LAPSED` → the call's wait is born dead: the message still
delivers, the caller never waits, the server's reply lands on a target
that already left (`reply target N not waiting for server`) and is
discarded. vfs's mount pulls (`PULL_TIMEOUT_US = 0`) can never drain a
provider stream → `BlockVfsTransport::new` Err → bounded
`mount_and_serve` retries exhaust → `[VFS] FAIL reason=mount` → `park()`
→ `vfs` never registers → shell's `LOOKUP vfs` spins UNKNOWN and the
boot wedges. The one-line heal returns `0` verbatim for a zero budget,
restoring the unarmed leg for every caller through the shared helper.

### F-E2E-SVC-2 detail

`BOUND_INTERRUPTS` is per-binding (16 slots); several bindings may
share one physical line. The three reap callsites
(`SYS_CNODE_REVOKE`, `SYS_INTERRUPT_BIND`, `SYS_INTERRUPT_MSI_BIND`
and the unbind sweep) masked `dead_irq` unconditionally — masking the
line for a still-live co-binding. New consult
`abi::irq_line_still_bound(irq)` scans the registry post-evict; the
IOAPIC mask now runs only when no live binding remains.

### F-E2E-SVC-3 evidence trail (HEALED)

1. All service domains register (console/pm/tmpfs/vfs/shell +
   `serving door=97`); `[uart] claimed`, `irq4 bound notif=102`,
   `irq4 armed` — the RTE unmasks on `SYS_IRQ_ACK` (no refusal prints).
2. The injected LF/`Z` bytes never produce `irq4 fired`,
   `rx drained n=`, `read byte` — IRQ4 delivery itself is dead.
   Healthy reference `kernel/logs/track-u7/…tcg.log`: `irq4 fired`×14,
   `read byte`, `close ack`, `veridian> `×14, only transient
   `busy` (64) — same code path worked.
3. ~70 lines post-claim, a `SYS_CNODE_REVOKE` (pm's `PROBE_SLOT`
   cleanup region) triggers a dead-binding reap on IRQ4
   (`still_bound=false` — the console's own binding is already dead or
   invisible to the sweep by then; a second reaps IRQ1 at ~28k).
4. `SYS_CNODE_COPY: invalid source capability pointer` storms in the
   same window (pm probe + delegation copies) — consistent with a
   delegation-time cap-tree death or a liveness-verdict regression
   upstream of the binding.
5. Downstream: evidence client parks in `READ_POLL_BOUND × 400ms`
   (effectively unbounded), epoch held → shell HELLO `reason=busy`
   ×~400k → `veridian> ` never emits.

Suspects: `corr-w25-cap-lifecycle` F-CL-1..6 (edge-liveness /
REVOKE-cascade changes), `w25-intx-latemask` authored-RTE path, or
`cap_still_live` verdicts on notification/handler caps. The binding's
absence at the first reap means either silent `unbind_irq_lines_for_claim`
teardown (claim anchor death) or a false `cap_still_live` verdict —
both converge on the cap-death side, not the IPC side.

### F-E2E-SVC-3 detail (corr-e2e-svc3 heal)

Lane `corr-e2e-svc3` reproduced the wedge at tip `a653081bc` and
re-derived it under the `uart-claim-mirror` diagnostic leg: the
reap printed `reaping dead binding on IRQ 4` ~57 lines post-arm
inside pm's delegation window, the IOAPIC masked, and no injected
byte ever delivered. Instrumented re-run (`dbg-diag1/`) showed the
binding's dead leg is the *handler* and its recorded CDT edge is
`alloc=true valid=true g=1` — fully alive, parent alive. The
notification leg was live too. So `cap_still_live` — the verdict
F-EXPIRQ-REV-2's reap consults on the handler — returned `false`
on a live edge.

Root cause: `cap_still_live` is `CapabilitySpace::cap_usable`, and
`cap_usable` computed its object leg through
`slot_matches_handle(cap_type, object_handle)` — a registry-slot
matcher whose `None` arm (every non-registry `CapType`:
`Interrupt`, `IoPort`, `VSpace`, `Policy`, `Authority`,
`VirtioDevice`, `Null`) returns `false` unconditionally. The
IrqHandler the `SYS_IRQ_CONTROL`/`SYS_INTERRUPT_BIND` doors mint is
a `CapType::Interrupt` singleton — its "object" is the packed
line range, no registry slot exists to match — so every minted
IrqHandler was born dead to `cap_usable`, and the first
`SYS_CNODE_REVOKE` after a bind reaped the armed binding and
masked the line. Latent since REV-01 (phase19): every prior
`cap_usable`/`slot_matches_handle` caller passes registry types or
registry roots, so the `None => false` arm never fired until the
reap's handler consult. The `SYS_CNODE_COPY: invalid source` storm
was not causal — it is pm's pack-probe retrying on the
not-yet-delivered delegation sentinel, benign pre-delegation
retries in the same window.

Heal: `cap_usable` computes its object leg through
`cap_names_live_object(cap)` — `registry_table() == None` caps are
live iff `object_gen == GEN_NONE` (the stamp `Capability::new`
produces), arm-identical to `slot_matches_handle` for every
registry type and the predicate `lookup_slot_cap_coords`'s
live-object arm already uses. Healed at the use-side predicate so
every `cap_usable`/`cap_still_live` consumer of a non-registry cap
is covered. Companion heals in the same wedge: shell's
`stage_span` extends one slot to `1340..1435` (the e2e-svc wave's
growth carried its demand to 95, one page past the declared span —
`staging demand 95 exceeds declared span 1340..1434` had refused
the spawn outright); `tools/run-userland-tcg.sh` restores `nxt`
(never defined in the merged script — bash aborted after `help`)
and seeds `w` (the `wait pid=` verdict counter was unbound at the
first sustained leg), and removes the premature honest-close
`quit` the merge parked before the sustained block (`quit` runs
`park()` terminally -- post-quit legs can never answer; the
close's evidence markers now ride the post-storm `quit` at leg
32). Verified (`verify-r4/`): `run-userland-tcg.sh --repeat 3
--timeout 900` reaches `veridian> ` on all 3 iterations -- 30
prompts each, 0 `reason=busy`, full typed sessions ending
`exit=0` with chains `AR!BV!GCP!X!T!S!D1!D2!D3!Y!F!H!K!BC!E2EO!`
-- evidence `kernel/logs/corr-e2e-svc3/verify-r4/`.

`check-boot-smoke.sh` does **not** pass at the lane head,
recorded honestly rather than re-keyed: (a) its `run bye 7`
argv gate rides multi-push RUNV, whose `SPAWN_OP_ARG` frames
arrive corrupted at the pm door -- `F-E2E-SVC-4`, minted OPEN
below (kernel IPC send-queue integrity, regression window
`eb06d217b`..`0df461250`); and (b) a flaky
`pm absent`/`spawn absent` boot axis seen on several consecutive
smoke boots (pm's domain never registers; `run *`/`ps` answer
`pm: door absent or epoch busy`) -- unrooted, timing-sensitive,
independent of the IRQ heal (runner boots registered pm every
iteration). Both are recorded for a follow-on lane rather than
re-keying the smoke's own acceptance. The runner's `wait_count
... || exit 0` cascade also truncates the post-echo legs once a
sustained leg fails, so storm/dead-band/kill/quit-park coverage
is incomplete while SVC-4 stands.

### F-E2E-SVC-4 detail (corr-e2e-svc3 finding, OPEN)

**Relationship to `F-E2E-VFS-5` (AUDIT_FINDINGS):** that OPEN
umbrella already minted `run echo -> ERR|SPAWN_ERR_UNKNOWN_OP`
under "delivered -1 phantom or mangled cptr". This finding is
the same symptom class with the decode carried one layer
deeper: the refused word is a live syscall number inside a
`length=0` record from a non-sender tid -- send-queue integrity
(a stale/spliced node delivering an empty `ipc_message` whose
word0 slot reads a live frame `rax`), not a mangled cptr on
the reply path. Either umbrella route lands the fix in kernel
IPC queue integrity.

Surfaced while verifying the SVC-3 heal: scripted `run echo e2e
storm` (argc=3) answers `run echo: unknown-op` and the smoke's
`run bye 7` (argc=2) answers `run bye: unknown-op` -- while
every argc=1 run (`run bye`, `run fetch`, `run ask`, `run
bench`) spawns normally and `run nosuchprobe` correctly answers
typed not-found. Decoded evidence (pm-side instrumented reply
packing, all DIAG reverted before commit):

- `err-raw-7427` = `3 | 29<<8 | 0<<24` -> refused `op=29`
  (`SYS_VSPACE_CREATE`) at the *first* armed push.
- `err-raw-16785155` = `0x01001D03` -> `op=0x1D` (29),
  `next_seq=1` -- the armed epoch's real second push.
- `err-raw-452992771` = `0x1B001F03` -> `op=0x1F` (31,
  `SYS_IOPORT_ENABLE`), and the full decoded delivery pack:
  `out.sender_tid=27` (a tid that never staged a message on
  that endpoint), `out.info.length=0`, `out.extra_caps_count=0`,
  `bound_tid=0`, `out.words[1]=0`.

`length=0` is the `MessageRegisters::empty()` stamp -- no real
sender writes a zero-length call -- pointing to a stale or
spliced send-queue node popped on the `SYS_REPLY_RECV` chain:
`kernel/src/ipc/endpoint.rs` `send` pushes a node via
`push_send(sender_idx)` even when the `THREADS[sender_idx]`
entry is absent, and `receive`/`pop_send` then clones
`entry.tcb.ipc_message` -- `MessageRegisters::empty()` -- while
the chain's word0 slot carries the frame `rax` of whichever
syscall the popped index was mid-flight in (29/31 observed).
`pending_fault`/`send_fault` legs were ruled out by shape
(fault notifications deliver `length=4` and `words[0]=rip`).
The exact recycle path that lands the stale node is unproven --
hence OPEN, not healed: the deepest correct site is kernel IPC
queue integrity, beyond this lane's IRQ charter.

Break window proven against committed logs: `eb06d217b` +
`d0b7d7840` (2026-09-28) green vs `0df461250` (2026-10-12)
broken. Client proven clean end-to-end: `spawn_runv` writes
`amsg.words[0]=SPAWN_OP_ARG(0x7C)` per frame, `ipc_call` passes
`rsi=msg.words[0]` verbatim, and words[1..] travel via the r8
extra-words copy -- the corruption is delivery-side only.

## Evidence

- `kernel/logs/e2e-userland-services/` — the instrumented runs
  (`dbg*.log` = held-ring tee debugging; `heal1.log` = post-heal boot;
  cmd sidecars).
- Sidecar: `kernel/logs/solo-integration/e2e-userland-services.cmd.txt`.
- Pin: `kernel/tests/r01a-host/src/r_e2e_userland_services.rs` —
  healed-literal asserts, runner receipt surface, records files.
