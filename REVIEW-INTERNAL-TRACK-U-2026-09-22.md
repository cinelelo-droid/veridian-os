# REVIEW-INTERNAL-TRACK-U — 2026-09-22 (Track U-rev)

**Verdict: REVISE** — 0 critical / 2 major / 7 minor / 9 notes.

Every ledgered evidence claim for U2..U5 reproduces verbatim from the
cited artifacts — zero fidelity defects, and every claimed TCG verdict
line exists in the raw logs quoted below (U2 is the single exception
by *class*: its claims are sidecar-transcribed, no committed raw TCG
log — recorded as n-U-1, not a fidelity failure). R-U-1..R-U-7
fidelity is clean: nothing outside init spawns a domain
(`spawn_driver_domain` has exactly two callsites, both in init), the
pool refusal is typed `pool-exhausted` — never a hang or panic — and
the CDT-bound death path is typed `spawn-failed`, not a wedge. Nothing
writes to blk; no `SYS_DEBUG_*` door exists anywhere; the console and
spawn wires are D3-patterned to the letter. The host suite re-measures
**2344/0/19 +19 doctests** — +17 over HEAD's 2327, all 12 review pins
plus the 5 contract tests the new mount pulls in.

But two **major** adversarial findings need a corrective lane before
U6/U7 land on top:

1. **RUN accepts the entire initramfs and dead spawns never return
   their band** — the door resolves *any* tar member as `<name>.elf`,
   the archive contains all seven service ELFs, and `pool.release` is
   reachable only on a `spawn_driver_domain` refusal. A service ELF
   spawned under the claims-free spec dies or parks immediately with
   its 32-slot band held; two such runs wedge `pm` permanently, and
   `ps` still reports them `state=live`.
2. **Every spawned program is minted service-grade authority** — a
   WRITE endpoint to the registry (register, not lookup) plus the full
   bootstrap untyped with ALL rights. Under append-only + first-match
   registry semantics a spawned program can squat absent service names
   permanently or exhaust the 32-row table, and drain the shared
   2048-node CDT arena — the exact bound the architect accepted as the
   spawn limit at U5.

## Findings

### M-U-1 (major) — RUN's program set is the whole initramfs, and a spawned domain's death permanently holds its pool band

`init/src/spawn_door.rs:200` resolves the operand against the boot
initramfs tar with no program-set bound:

```rust
let member = archive.find_file(member_str)  // member_str = "<name>.elf"
```

`tools/run-u5-spawn-tcg.sh:230-252` stages the archive with the full
service fabric — `virtio_blk_driver.elf`, `vfs_server.elf`,
`console.elf`, `shell.elf`, `hello.elf`, `assistant.elf`,
`registry.elf`. `run registry` therefore loads a *service domain* ELF
under the spawned spec (`requests: &[]`, `claim_span: EMPTY`,
`service: None`) — its `ipc_receive` on a never-minted service
endpoint fails/parks at once, and the domain becomes a zombie.

The wedge: bands are released only inside the failure arm of the RUN
call itself (`init/src/spawn_door.rs:264-267`, `pool.release` on
`!spawn_driver_domain`); nothing reaps a band once the domain is
started — parked or dead is indistinguishable to the door, and
`proc_table` rows are optimistic `STATE_LIVE`
(`init/src/proc_table.rs` — append-only, no death observation). With
`MAX_SPAWNED_PROGRAMS = 2`, **two dead runs permanently close the
spawn surface for the rest of the session** while `ps` continues to
report them live. Verified reachable today: the scripted run shows
`[SPAWN] run hello -> band 0` / `band 1` then `pool-exhausted` — the
same shape on a dead program is identical minus `[HELLO] alive`.

Disposition: corrective lane. Bound the RUN operand (a `pm`-declared
spawnable manifest or an exclude-set covering the service ELFs), and
either reap bands on observed death or state the honest bound —
today the ledger names the CDT arena but not "two dead runs close
the door forever."

### M-U-2 (major) — spawned programs carry service-grade authority: registry WRITE mint + full bootstrap untyped with ALL rights

`init/src/loader.rs:2745-2757` mints `CPTR_REGISTRY_ENDPOINT` WRITE at
child slot 96 for every `registry_door: true` spec — the same mint a
service domain needs to *publish*, handed to what U5 frames as a
"service client" (`registry/src/main.rs:26-44` is append-only, 32
rows, no dedupe, first-match lookup). A spawned program can
`OP_REGISTER` — permanently squat an absent service name (every later
lookup resolves the squatter first) or burn all `MAX_SERVICES=32`
rows.

And `loader.rs:2368-2392` mints the bootstrap untyped with
`CapRights::ALL` at child slot 1 (`grant_untyped: true` on the
spawned spec) — the spawned program can retype objects to exhaustion:
the shared `MAX_CDT_NODES=2048` live-cap arena — the architect's own
accepted spawn bound — drains from *inside* a spawned domain, wedging
all later service and program spawns. Both mints are only uniform
because the claims-free template is uniform; the spawned domain
provably needs neither (hello uses lookup only, no retypes).

Under the trusted-userland model this is latent — but RUN is the door
where the program set becomes runtime-determined, and the archive it
reaches is not the set the authority was sized for.

Disposition: corrective lane. Spawned spec should mint a
lookup-scoped registry cap (or none until U8 delegation is designed)
and drop `grant_untyped` for the spawned class.

### m-U-1 (minor) — cap-deposit revoke covers HELLO only; deposits on any other op leak server CSpace slots

Both doors revoke deposited caps inside the HELLO arm alone —
`init/src/spawn_door.rs:339-342` (`cnode_revoke(out.cap_slots)`, ≤3)
and `console/src/main.rs:258-260` (`cnode_revoke(out[13])`, guarded by
`out[12] > 0`, so a HELLO carrying 2+ deposits also leaks). A caller
depositing caps on RUN/WRITE/READ/etc. permanently burns a slot in
the *server's* CSpace — unbounded accumulation across epochs ends in
the door's own CSpace exhaustion.

Disposition: fix-in-place — revoke deposits on every op arm (or
refuse deposit-bearing requests pre-HELLO), symmetric with the
contract's deposit hygiene claim.

### m-U-2 (minor) — IRQ-4 rx can wedge: a byte arriving between drain and IRQ_ACK is lost on the edge-triggered line

`console/src/main.rs:347-364`: the rx thread does `wait →
uart_drain_rx → irq_ack`. The kernel masks IRQ-4 on delivery
(`idt.rs:183`) and `SYS_IRQ_ACK` unmasks it (`syscall/mod.rs:4233`);
ISA IRQ-4 is authored edge-triggered (`ioapic.rs:81-87`). A byte
arriving in the drain→ack window is latched in the UART FIFO but its
edge fires while the line is still masked — ack re-arms *after* the
edge was consumed, so no notification is ever posted and the byte
sits unread until the next byte rescues it. On a console the lost
event is the user's last keystroke.

Disposition: fix-in-place — drain→ack→drain-again (re-drain after
unmask), or ack-then-drain; one-line ordering change, no contract
impact.

### m-U-3 (minor) — `aux_tcb` mints at `aux.child_slot`, never checked against the claim-span-defended `spec.reserved_slot`

`init/src/loader.rs:2722-2735` mints the aux TCB WRITE cap at
`aux.child_slot`; the territory claim_span defends is
`spec.reserved_slot` (console: both are 34 — `reserved_slot:
Some(34)` + `child_slot: 34`). Nothing asserts the two are equal: a
future spec pair can mint the worker TCB into child territory the
preflight never defended — a silent authorization gap between the
defended slot and the minted slot.

Disposition: fix-in-place — one `assert_eq!`/refusal when
`aux.child_slot != spec.reserved_slot` (u_rev pin asserts the table's
current consistency; the door-side check is the missing piece).

### m-U-4 (minor) — ERR taxonomy drift: an empty HELLO version window is `unsupported-version` on the pm door, `malformed` on the console door

Same malformed request shape, two refusal codes —
`spawn_contract.rs` documents empty-window →
`SPAWN_ERR_UNSUPPORTED_VERSION` while `console/src/main.rs:265-268`
raises `CONSOLE_ERR_MALFORMED` for it. Closed alphabets hold per-door,
but a client library handling both doors can't share the
malformed/refusal split.

Disposition: carry to contract v2, or record-only — pin now asserts
each door's alphabet is closed and disjoint.

### m-U-5 (minor) — shell `con_read` conflates ERR and NONE: a foreign-session BUSY reads as "no byte"

`shell/src/main.rs:142-150` treats `CONSOLE_OP_ERR` and
`CONSOLE_OP_NONE` identically. Under contention (the console's
single-epoch BUSY) a real refusal is indistinguishable from an empty
RX FIFO — line discipline silently drops the distinction and spins.

Disposition: fix-in-place — distinguish ERR from NONE; the shell
owns the console epoch so the drift is latent today.

### m-U-6 (minor) — vfs read staging survives epoch close: a new session's NEXT-first pull can serve the prior session's staged bytes

`vfs_server/src/main.rs:473-476` (the D3_OP_CLOSE arm) closes the
epoch but leaves `RD_STAGE`/`RD_OFF`/`RD_LEN` untouched
(`vfs_server/src/main.rs:423-425` set them per-read). The D3
discipline permits NEXT-before-READ pulls and the door expires
"unused staged data" per contract — but the expiry isn't implemented:
a HELLO + NEXT on a fresh epoch can drain staged bytes the previous
session read. Single-requester policy keeps reachability low; the
cursor state is nonetheless cross-epoch.

Disposition: fix-in-place — zero the staging triple on epoch close
(same close arm).

### m-U-7 (minor) — vfs `D3_VFS_CLOSE` replies bare `0`, not an ACK-class word

`vfs_server/src/main.rs:543-547` returns literal `0` on CLOSE where
the door's other replies carry `class | payload<<32` — a client
decoding the reply alphabet sees class 0 (no class). Cosmetic on the
wire, inconsistent with every other door.

Disposition: record-only (pre-existing inconsistency — flagged for
the corrective lane's sweep).

### n-U-1 (note) — U2 is the only row without a committed raw TCG log

`track-u2`'s evidence is sidecar-transcribed
(`kernel/logs/solo-integration/track-u2.cmd.txt:123-124`: "iter1
exit=124, iter1_blkconf_verdict=PASS — all 28 conformance legs") — no
`kernel/logs/track-u2/` raw log exists in-repo. The claims reproduce
from the sidecar text; the verbatim-artifact class every other row
carries is absent.

Disposition: record-only — re-staging the run is the corrective
lane's option, not a fidelity defect.

### n-U-2 (note) — kernel SYS_PRINT keeps writing COM1 after the domain's UART claim — "claim-owned once bound" is not TX-exclusive

R-U-2's letter says UART is claim-owned once bound; observed
verbatim, kernel debug lines interleave inside shell output
post-claim — `commands: help echo ls cat ask ps domains mounts[SCHED]
IPC_TIMEOUT_ARMED idx=12 deadline=1957096`
(`track-u4/track-u4-shell-tcg.log:2454`) and `parking (not a
sh[SCHED] IPC_TIMEOUT_ARMED` (`:310812`). Functionally harmless —
it's what makes the TCG evidence legible — but the literal ruling
isn't what runs.

Disposition: record-only — the corrective lane can either gate
kernel prints post-claim or the architect amends the posture; the
interleave is also the current evidence channel.

### n-U-3 (note) — proc rows are optimistic `STATE_LIVE`; no death observation exists

`init/src/proc_table.rs` records at spawn and never revisits — parked
and dead domains both report `state=live` (verbatim ×2 in the U5
log). Contract-documented ("state=live is the only thing the table
can honestly corroborate") — recorded carry to U8's lifecycle wire;
feeds the M-U-1 wedge shape.

### n-U-4 (note) — `ask` silent stale-break leaves the pull arm hot when the epoch isn't lapsed

`shell/src/main.rs:613-619` — the bounded-stale NEXT drain breaks
silently at >64 stale replies while `!lapsed`; `armed` stays set and
a later `ask` re-enters the same ASSIST epoch mid-cursor. Bounded,
not wrong-session (sid-scoped cursor makes that impossible —
verified), but the arm surviving a silent break is a latent state
edge.

### n-U-5 (note) — `platform_claim` spec fields carry no device-identity authorization

The IoPort/Interrupt mints (`loader.rs:2682-2716`,
`claim_span::check_window` on `{base, +2}`) authorize *position* —
the claim is whatever the spec table declares; there is no inventory
↔ device-identity proof that the claimed window is a real device
entry. Consistent with the trusted spec-table channel — recorded so
the U3 "architect call" stays visible.

### n-U-6 (note) — spawned-domain runtime appetite is unbounded within the granted untyped

The ALL-rights bootstrap untyped (M-U-2) additionally lets a spawned
program retype to CDT-arena exhaustion from inside — the DoS shape is
memory-objects only (no IoPort/Interrupt masters in the child's
cspace, so no hardware path) but it wedges the shared arena the rest
of the spawn fabric depends on. Recorded with M-U-2's disposition.

### n-U-7 (note) — `console_contract`'s in-file tests were unbuildable dead code — fixed minimally to mount them

`shared/src/console_contract.rs` shipped a test calling
`array.dedup()` — a `Vec`-only method; the module was never mounted
in any suite, so the file's own tests had never compiled anywhere.
This lane fixes the dead line (`sorted.windows(2).all(|w| w[0] !=
w[1])`) and mounts the contract — its 5 in-file tests now run under
the counted suite.

### n-U-8 (note) — lane-start base drift: prompt's 2318 vs measured HEAD 2327

Base given as 2318; `git stash` + re-run measures **2327** at HEAD —
+9 from later pin lanes between the cited figure and today. Suite now
2344 (+17 = 12 u_rev pins + 5 mounted contract tests). No test was
weakened; every addition asserts, none relaxes.

### n-U-9 (note) — IRQ-4 binds authored masked; no pre-arm spurious fire

Consistent with the U3 sidecar's claim: bind leaves the line masked
(`idt.rs:183` delivery-mask + `SYS_IRQ_ACK` unmask discipline); the
first byte's edge is the first delivery. Verification note only.

## Row-by-row verdicts (each with verbatim evidence)

### U2 — `userland_rt` runtime crate — VERIFIED (with the artifact-class caveat n-U-1)

Claims: host suite held 2234, scoped checks clean, blk-conf 28-leg
PASS through the moved client, g3-assist wedge preexisting. The
sidecar carries the transcribed verdict
(`track-u2.cmd.txt:124`: "iter1_blkconf_verdict=PASS — all 28
conformance legs") — no committed raw log exists. The landed
mechanism is what the ledger says: `.weak _start` trampoline stores
`rdi` into `ENTRY_RDI` as its first instruction then jumps
`rust_entry` (`userland_rt/src/lib.rs`) — a program can skip
corroboration only by choosing to (opt-in self-check, as designed);
the trampoline itself can't be bypassed since the spec's `rust_entry`
is resolved through it. call/recv/reply/NEXT/lookup legs all match
the wire shapes. Foundational zero-drift: pin-verified.

### U3 — `console` domain — VERIFIED

Every chain cited reproduces verbatim:

- IRQ-4 bind: `[SYSCALL] SYS_INTERRUPT_BIND: Bound IRQ 4 to
  Notification 3 with badge 0x1` (`track-u3/track-u3-console-tcg.log:411`)
- rx leg: `[CONSOLE] rx thread started` (`:405`), injected `~K~` →
  `rx byte=0x000000000000007e` / `0x4b` / `0x7e`, `rx drained n=3`
  (`:569-572`)
- The door served the read; blk-conf non-regression verdict sits in
  the sidecar.

Mechanism review: dispatch lattice is D3-patterned (HELLO-bound epoch
by sender_tid, malformed window → ERR, len-bounded WRITE ≤48,
byte-or-none READ, bounded FLUSH, idempotent owner-only CLOSE);
16550 init + claim mints verified at `loader.rs:2682-2716` (ioport
0x3F8..0x400 end-exclusive = exactly the 8 UART ports — not an
over-claim). Findings riding it: m-U-1 (deposit leak), m-U-2 (IRQ
wedge window), m-U-3 (aux_tcb↔reserved), n-U-2 (post-claim kernel
prints).

### U4 — `shell` domain — VERIFIED

Every claimed exchange reproduces verbatim:

- `commands: help echo ls cat ask ps domains mounts` —
  `track-u4/track-u4-shell-tcg.log:2454` (with the post-claim
  `[SCHED]` interleave of n-U-2 mid-word)
- `u4 shell live` — `:3717`
- `VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk` — `:417`
- `generated emitted=32 bytes=91` (real ASSIST tokens through the
  second-client leg) — `:310591`
- `shell: console epoch released, parking (not a shutdown)` —
  `:310812`

Mechanism review: line discipline is safe (LINE_CAP=128 truncation,
bounded backspace, non-UTF8 drop); the orphaned-NEXT hazard the
ledger names is **contained** — the ASSIST cursor is sid-scoped so a
lapsed pull can't serve tokens to the wrong session
(`assistant/src/main.rs` owner:tid gate → BUSY on foreign ops);
`pm_open`/`pm_close` deposit ownership is clean; `quit` parks
honestly. Findings: m-U-4 (ERR taxonomy), m-U-5 (ERR/NONE
conflation), m-U-6/m-U-7 (vfs close-path drift), n-U-4 (silent
stale-break).

### U5 — `pm` spawn door + SpawnPool + proc table — VERIFIED, with both majors riding it

Every claimed line reproduces verbatim:

- `[SPAWN] door thread armed` — `track-u5/track-u5-spawn-tcg.log:485`
- `[SPAWN] registered as pm` — `:517`
- `no-such-program` — `:1296`
- `[SPAWN] run hello -> band 0` / `-> band 1` — `:1360` / `:1577`
- `[HELLO] alive` + `domain-arm corroborated` + `done` — `:1365-1371`,
  `:1582-1588`
- `pool-exhausted` — ×2 (`:1661`, `:1729`), typed refusal, never a
  hang
- `state=live` — `:1376`, `:1593`
- `processes (pm door LIST):` — `:1422` (7 `pid` rows) → `:1780`
  (8 rows incl. `hello` ×2 — `:1513`, `:1878`, `:1891`)
- CDT bound honest: `SYS_RETYPE: failed to allocate CDT root node` →
  typed `spawn-failed`, door unwedged —
  `track-u5-cdt-bound-draft.log:1121`, `:1648`, `:1669`, `:1692`

Mechanism review: the dispatch lattice (HELLO/malformed → busy →
unsupported-version → bind+lapse; idempotent owner-only CLOSE; gated
RUN·LIST·STATUS·NEXT) is the cleanest door in the track; RUN's name
guard `[a-zA-Z0-9_-]` forecloses tar traversal; pool geometry
verified disjoint (door 1059-1064, bands 1065..1129, 2×32, stage 29).
R-U-3 holds — `spawn_driver_domain` callable only from init's static
table + this door. Findings: M-U-1 (program set + no reap → permanent
wedge), M-U-2 (authority over-grant), m-U-1 (deposit leak), n-U-3
(optimistic live rows).

## Cross-cutting refusal-path audit

Every adversarial probe lands on a typed refusal — zero panics, zero
hangs found on the landed surface:

- RUN nonexistent ELF → `no-such-program` (typed, verbatim `:1296`);
  corrupt ELF → `elf_demand_pages` parse refusal before any pool
  touch; demand >29 slots → `PROGRAM_TOO_LARGE` before acquire.
- Pool exhaustion → `pool-exhausted` (typed, verbatim ×2); CDT arena
  exhaustion mid-spawn → `spawn-failed` after full `spawn_unwind`
  (claims+sync+service+aux+stage+tcb+cnode unwound —
  `loader.rs:2138-2165`), the door stays live — proven verbatim in
  the CDT draft log.
- STATUS on dead/absent pid → typed `no-such-pid`; LIST epoch is
  pull-disciplined (NEXT streams, DONE terminates); double-RUN of
  the same name → second band (no dedupe — honest, pid 2 distinct).
- vfs `D3_OP_CLOSE` — owner-only (`out[0]==session_tid`) AND
  idempotent (`!session_open ||` short-circuit ACK) — verified at
  `vfs_server/src/main.rs`: a foreign close can't kill another's
  epoch; a double close is a clean ACK.
- Registry/HELLO arms: malformed/empty-window/busy/unsupported-version
  all typed on both doors; closed ERR alphabets (7 console, 10 spawn)
  pin-verified.
- `corroborate_ddenv_zero` is opt-in by design (hello exercises all
  three legs: entry-rdi + arg0 + zero-entry map).

## Suite honesty

`cargo test` at lane HEAD re-measures:

- **HEAD (pre-pins): 2327 passed / 0 failed / 19 ignored** (prompt's
  cited 2318 is +9 stale — pin lanes landed between; n-U-8)
- **post-pins: 2344 / 0 / 19 + 19 doctests** — +17 = 12 `u_rev` pins
  + 5 `console_contract` in-file tests the new mount pulls into the
  counted suite
- No existing test weakened, removed, or relaxed — the only edit to
  shipped test code is the dead `dedup` line (n-U-7) which had never
  compiled.
- Pins added only where a structural assertion was missing: console
  contract D3-shape (ops contiguous 0x60-0x64, replies 0x65-0x68,
  closed 7-ERR alphabet, `class|payload<<32` codec parity with the
  spawn door, VB1 negotiate, features can never grant); console×spawn
  band disjointness; R-U-3 (`spawn_driver_domain` absent from every
  userland source, exactly 2 init callsites); R-U-6 (no `SYS_DEBUG`
  symbol on the whole landed surface); RUN charset/traversal guard;
  `pool.release` rollback-only callsite; HELLO deposit-revoke
  presence; `registry_door`/`service` preflight exclusivity;
  aux_tcb↔reserved_slot table consistency.

## Diff hygiene

- In-scope only: the lane's merge surface (`399499b..269db94` over
  `userland_rt/ user/ console/ shell/ init/ shared/src/*_contract.rs
  vfs_server/ docs/USERLAND.md`) contains no out-of-scope edits;
  `git log` shows each step's diff confined to its declared files.
- Sidecars present: `track-u2..u5.cmd.txt` all committed;
  `kernel/logs/track-u{3,4,5}/` raw logs present; U2 raw log absent
  (n-U-1 — the sidecar is its only artifact).
- No mass-format noise: no `fmt` drift in the range; the review's own
  diff is confined to `u_rev.rs` (new), two `#[path]` mount blocks +
  one `pub mod` line in `lib.rs`, and the one-line dead-test fix in
  `console_contract.rs`.

## Evidence reproduction (the greps, verbatim)

```sh
# U3 console — IRQ-4 bind + injected ~K~ rx leg
grep -n "Bound IRQ 4" kernel/logs/track-u3/track-u3-console-tcg.log
# 411:[SYSCALL] SYS_INTERRUPT_BIND: Bound IRQ 4 to Notification 3 with badge 0x1
grep -n "rx byte\|rx drained" kernel/logs/track-u3/track-u3-console-tcg.log
# 569:~[CONSOLE] rx byte=0x000000000000007e / 570:K ... 0x4b / 571:~ ... 0x7e / 572:rx drained n=3

# U4 shell — scripted exchanges + ASSIST tokens + honest park
grep -an "commands: help echo\|u4 shell live\|VERIDIAN-D1-FILE\|epoch released\|generated emitted=" \
  kernel/logs/track-u4/track-u4-shell-tcg.log
# 417  [D1] VFS read "hello.txt" = VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk
# 2454 commands: help echo ls cat ask ps domains mounts[SCHED] IPC_TIMEOUT_ARMED ...
# 3717 u4 shell live[SCHED] ...
# 310591 [ASSIST] generated emitted=32 bytes=91 ids=432,383,...
# 310812 shell: console epoch released, parking (not a sh[SCHED] ...

# U5 spawn — full chain + typed pool-exhausted + LIST 7->8
grep -an "door thread armed\|registered as pm\|no-such-program\|run hello\|state=live\|pool-exhausted\|pm door LIST" \
  kernel/logs/track-u5/track-u5-spawn-tcg.log
# 485 door thread armed / 517 registered as pm / 1296 no-such-program
# 1360 run hello -> band 0 / 1577 band 1 / 1661+1729 pool-exhausted
# 1422 processes (pm door LIST): → 7 pid rows; 1780 → 8 rows (hello x2)
grep -an "SYS_RETYPE: failed to allocate CDT root node\|spawn-failed" \
  kernel/logs/track-u5/track-u5-cdt-bound-draft.log
# 1121, 1648, 1692 CDT-root alloc failures; 1669 spawn-failed — door unwedged

# Suite
cd /tmp && RUST_MIN_STACK=16777216 cargo test \
  --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml
# HEAD: 2327/0/19 ; with pins: 2344/0/19 +19 doctests
```

## Exit recommendation

**REVISE — one corrective lane before U6/U7 land, in this order:**

1. Bound RUN's operand (manifest or service-ELF exclusion) and close
   the band-leak — reap on observed death or a stated bound (M-U-1).
2. Narrow the spawned mints — lookup-scoped registry EP, drop
   `grant_untyped` for the spawned class (M-U-2).
3. Fix-in-place sweep: deposit-revoke on every op arm (m-U-1), IRQ-4
   drain ordering (m-U-2), aux_tcb↔reserved assert (m-U-3), vfs
   staging reset on close (m-U-6).
4. Record-only items roll into U8's lifecycle ledger (m-U-4, m-U-5,
   m-U-7, n-U-3, n-U-4); n-U-2 needs an architect posture call
   (gate kernel prints vs amend "claim-owned once bound").

U6/U7 may *proceed* in parallel on disjoint surface (tmpfs provider,
composition manifest) but shouldn't merge until the corrective lands —
both majors sit on the spawn path U6+ will exercise harder.
