# Lane 3 wave48 prep — live `ps`/`cap` data path design

Design only. No code, no ABI change in this document. Base: `orch47/lane3`
at `6f4df5f80`. Status of everything described as existing was verified in
this tree; everything proposed is marked as such. Nothing here is BOOTED
evidence.

## 1. Problem, as measured in this tree

The shell `ps` arm (`init/src/main.rs`, `execute_command`) prints a fully
hardcoded table ("Active system threads", TID/PRIO/NAME rows for idle×4,
init-tx, init-rx, keyboard_driver, console_server, interactive_shell).
Lane 1 wave47 established that the 7/8/9 "priorities" are actually
`tcb_create` user-arg values, relabelled the output as a static expected
layout, and documented the ABI gap for this lane. The `cap` arm prints an
init-known slot layout (0 self-root radix 6, 10 wait notif, 11 console
signal notif, 12/13 VFS grant after Lane 1's correction) with no live
probe behind it.

Facts that constrain the design, all verified in-tree:

- **The kernel already holds the live data.** `Tcb`
  (`kernel/src/sched/tcb.rs:152`) carries `tid`, `priority: u8`,
  `state: ThreadState`, `assigned_cpu`, `generation`, and a
  `name: [u8; 32]` + `name_len` field. `ThreadState`
  (`kernel/src/sched/lifetime.rs:18`) is a closed 0..=9 enum
  (Inactive/Ready/Running/BlockedOnSend/BlockedOnReceive/
  BlockedOnNotification/Suspended/Faulted/BlockedOnException/
  SwitchingOut). Threads live in `THREADS: [Mutex<Option<ThreadEntry>>;
  MAX_THREADS]` with `MAX_THREADS = 256`
  (`kernel/src/sched/scheduler.rs:25,202`).
- **The name field is never populated.** No code in `kernel/src/sched/`
  or `kernel/src/syscall/` writes `tcb.name`/`name_len`; only a unit test
  reads `tcb.name()`. Any design that prints kernel-held names must first
  add a naming path, or keep names init-known.
- **No enumeration or state query exists in the ABI.** 51 syscall numbers,
  dense 0..=50 (`SYS_EXIT_WAIT = 50` is last), append-only enforced by
  `tools/check-abi-freeze.sh` (identical twin sets in
  `kernel/src/syscall/abi.rs` + `shared/src/syscall_abi.rs`, dense
  numbering, no renumbering). The nearest precedent is
  `SYS_TCB_FAULT_GET_SNAPSHOT = 28`: `lookup_typed_cptr(..., CapType::Tcb,
  CapRights::READ)`, reserved args must be zero, structured
  `FaultSnapshotAbi` copied to a user out-pointer under the page-table
  edit lock, `0`/`u64::MAX` result.
- **TCB authority is WRITE-gated for control, READ only for snapshot.**
  Every TCB control op (create/configure/start/suspend/resume/delete/
  set-priority/migrate/fault-handler/fault-reply) looks the cap up with
  `CapRights::WRITE`; only `FAULT_GET_SNAPSHOT` accepts READ. Cross-root
  control additionally requires REVOKE
  (`ensure_tcb_target_isolation`, `kernel/src/syscall/helpers.rs:237`:
  caller root == target root, or cap has REVOKE). The shell runs in its
  own dedicated cspace root (radix 6, 64 slots; occupied 0, 10, 11, 12,
  13) and holds **no** TCB caps at all.
- **The telemetry page is already a live, read-only channel.** One
  kernel-owned frame mapped `PRESENT|USER` (no WRITABLE) at
  `0x7FFF_FF00_0000` into every new vspace
  (`kernel/src/mm/vmm.rs:843-856`), never reclaimed on vspace destroy.
  `TelemetryData` (`shared/src/syscall_abi.rs:281`) is 64 B: four
  `AtomicU64` counters + per-core array. The shell `mem` arm reads it
  directly; Lane 1 pinned the layout with compile-time asserts. It has
  no magic/version word.
- **Init knows the spawn list; the shell does not.** Init creates every
  system thread (`tcb_create` call sites throughout `init/src/main.rs`,
  including console `CPTR_CON_TCB` and shell `CPTR_SHELL_TCB = 2000`),
  but that knowledge lives in the init thread. There is no init→shell
  channel carrying a task list; the shell's only IPC authorities are
  the console signal/wait notifications and the VFS grant pair
  (slots 12/13, WRITE-only request / READ-only reply, badge 0).
- **`cap` already has one live query available.** `SYS_CSPACE_ROOT_RADIX
  = 11` returns the caller's own root radix bits; the shell does not
  call it today. There is no per-slot introspection syscall.

## 2. Option (a) — capability-gated thread query syscall

New append-only number `SYS_TCB_QUERY = 51`, modelled exactly on
`SYS_TCB_FAULT_GET_SNAPSHOT`:

```
SYS_TCB_QUERY(tcb_cptr /* READ */, out_ptr /* *mut ThreadInfoAbi */,
              reserved = 0, ...)
  -> 0 on success, u64::MAX on any refusal
```

```rust
#[repr(C)]
pub struct ThreadInfoAbi {   // shared/src/syscall_abi.rs, twin-identical
    pub tid: u64,
    pub generation: u64,
    pub state: u64,          // ThreadState discriminant 0..=9
    pub priority: u64,       // 0..=255
    pub assigned_cpu: u64,
    pub name: [u8; 32],      // zero-filled until naming lands (§5)
    pub name_len: u64,
}
```

Enumeration model: **curated grants, not kernel enumeration.** Init
mints READ-only copies of the system threads' TCB caps into the shell
root (proposed slots 16..=31, recorded in the slot canon and
`tools/check-cspace-slots.sh`), and `ps` queries each granted slot,
skipping refusals. The shell can only ever see threads init chose to
show it. A cursor/enumeration variant (index into `THREADS` with a
generation cookie) was considered and rejected for v1: it needs a new
authority object to gate it (any caller could enumerate everything),
whereas curated READ caps reuse the existing capability model with no
new cap type.

Isolation: the query is the one deliberate exception to
`ensure_tcb_target_isolation`. It must **not** require REVOKE (that
would hand the shell cross-root control authority — the exact thing
waves 46–47 removed). Instead: READ right on the TCB cap is sufficient
for query only, because the returned fields are non-sensitive
(no registers, no fault data, no cspace/vspace roots, no IPC state
beyond the coarse `ThreadState`). This exception must be a named,
pinned decision in the syscall handler, not a silent omission of the
isolation call. Note the pre-existing consequence to re-check at
implementation time: a READ TCB cap also satisfies
`FAULT_GET_SNAPSHOT`'s lookup, but that handler *does* enforce
isolation, so cross-root snapshot from the shell still refuses. That
asymmetry (query yes, snapshot no) is intentional and needs a negative
pin.

Authority analysis: READ-only TCB caps grant no control — every
mutating TCB op requires WRITE, and the shell root has no GRANT path
to amplify rights (mint/copy preserve-or-reduce; the shell holds no
untyped). Residual risk is information disclosure of tid/priority/
state/cpu for the curated set, to the shell only. That is precisely
what `ps` is for.

Freshness: on-demand, exact at query instant per thread; the table is
a sequence of per-thread snapshots, not a globally atomic snapshot —
acceptable for `ps`, and the generation field lets the shell detect a
slot whose thread died and was replaced between grant and query
(refusal or generation change ⇒ print `-` / omit, never stale data).

Cost: one ABI number (both twins + gate), one handler reusing the
snapshot copy-out path, init grant code + slot canon, shell rendering.
No periodic kernel work, no locking beyond the existing per-thread
`with_tcb_mut` read.

## 3. Option (b) — telemetry-page thread table

Extend the telemetry frame with a thread table after the 64 B header:
e.g. 64 entries × 48 B (tid, state/prio/cpu packed, name 32 B) = 3072 B,
fits the 4 KiB page with room for a seqlock/generation header. Kernel
rewrites it on a cadence (timer tick, or on thread create/delete/state
change), shell reads it lock-free like `mem`.

Advantages: zero new authority for the shell, zero new syscalls, `mem`
proves the channel, rendering is trivial.

Disadvantages, in order of severity:

1. **Global disclosure.** The page is mapped into *every* vspace. Every
   agent (llm, vision, virtio, future Linux-domain helpers) would see
   every thread's name/state/priority/cpu, forever, with no capability
   mediating it and no way to revoke. Waves 46–47 spent two waves
   removing exactly this class of ambient authority (dedicated cspace
   roots, grant-rights reductions, badge ownership). A world-readable
   process table is a step backwards, and it is also a timing/covert
   channel (state transitions of the keyboard/console/shell threads
   are observable by any agent).
2. **Update cost and locking.** State changes happen on every context
   switch; writing the table then means touching `THREADS` mutexes or
   maintaining a shadow table in scheduler hot paths. A tick-cadence
   rewrite (say 10–100 Hz) bounds cost but makes `ps` up to a tick
   stale and still needs a torn-read protocol (seqlock with generation
   counter; readers retry) that the current counter-only page does not
   have. Names still need a naming path (§5) before the table is
   useful.
3. **Capacity ceiling.** 64 entries in-page vs `MAX_THREADS = 256`;
   overflow policy (truncate? oldest?) becomes ABI-visible behaviour.
4. **Layout versioning.** The page has no magic/version today; adding a
   table forces that conversation anyway, for a channel whose readers
   cannot be enumerated.

Verdict: rejected as the primary path. It remains reasonable for
*aggregate* counters (what `mem` already does), not per-thread data.

## 4. Option (c) — init-to-shell IPC snapshot

Init keeps the authoritative spawn registry (role name, tid returned by
`tcb_create`, TCB cptr) and answers a shell request over a new endpoint
pair with a snapshot message (IPC carries 8 data words + 3 caps per
message, so a table needs a multi-message protocol or a shared frame).

Advantages: names are authoritative (init invented the roles), scoping
is exactly init's choice, no kernel change, no new syscall.

Disadvantages:

1. **State/priority would be stale or fabricated.** Init knows what it
   spawned, not current `ThreadState` or priority (the AI daemon's
   policy injection changes priorities at runtime). Without a kernel
   query, init can only report spawn-time facts — `ps` would be the
   current static table with extra steps and a false air of liveness.
   With a kernel query, option (c) collapses into option (a) plus an
   IPC hop.
2. **Init becomes a long-lived server.** Today init is a boot
   orchestrator; adding a request loop, endpoint lifecycle, badge
   discipline (cf. Lane 7 wave47 registry-hijack fixes: per-client
   badges, owner-checked registration), and failure modes (init busy/
   dead ⇒ `ps` hangs or lies) is a large lifecycle change for a
   diagnostic command.
3. **Protocol surface.** Multi-message table transfer, versioning,
   partial-failure semantics — all to move data the kernel already
   holds in exactly the right shape.

Verdict: rejected for state/priority. Init's spawn registry remains the
right source for the *curated grant list and role names* in option (a)
— that part of (c) is absorbed into the recommendation.

## 5. Recommendation — option (a), curated READ grants

Implement `SYS_TCB_QUERY = 51` as in §2, with init granting READ-only
TCB caps for the system threads into shell slots 16..=31 at shell
setup (fail-closed: a refused grant omits that row, never blocks shell
start). `ps` renders one row per granted slot from live query results:
TID, PRIO, STATE, CPU, NAME. Until a naming path lands, NAME comes
from the init-known slot→role table compiled into the shell (same
honesty class as today's `cap` layout, and labelled as such); tid/
prio/state/cpu are live from the kernel. That split must be visible in
the output header until names are kernel-held.

Naming path (phase 2, separate decision): `SYS_TCB_SET_NAME = 52`,
WRITE-gated like every other TCB mutation, isolation-enforced, copies
≤32 bytes into `Tcb.name`; init names each thread right after
`tcb_create`. Only then does `ThreadInfoAbi.name` become authoritative
and the shell's static role table retire. Do not overload
`SYS_TCB_CONFIGURE`'s arg block for names — it is spawn argv carriage
with its own gate, and conflating the two would blur both contracts.

`cap` live path, same wave: call the existing
`SYS_CSPACE_ROOT_RADIX` for the header line (radix stops being a
hardcoded claim), and add `SYS_CSPACE_SLOT_QUERY = 53` —
`(cnode_cptr /* READ, must be caller's own root */, slot, out_ptr)`
returning `{cap_type, rights, badge}` or refusal for empty slot —
so each listed slot is probed live and empty/occupied is truth, not
layout memory. Restricting it to the caller's own root keeps it
self-introspection only; querying foreign cspaces is explicitly out of
scope (that would be a capability-audit authority, a different and
much more sensitive design). Slot→role labels remain init-known text,
as today.

Update cadence: none. Both commands query on demand at keypress;
there is no periodic work, no cache, no staleness window beyond the
render itself.

### ABI discipline

- Append-only numbers 51/52/53 in both twins in the same change;
  `tools/check-abi-freeze.sh` must stay green (dense, identical sets).
  No POSIX verbs (INV-POSIX): `SYS_TCB_QUERY`/`SYS_CSPACE_SLOT_QUERY`
  are capability verbs, compliant.
- Reserved args zero, refusal is `u64::MAX`, copy-out under the
  page-table edit lock — all copied from `FAULT_GET_SNAPSHOT`.
- `ThreadInfoAbi`/`SlotInfoAbi` are `repr(C)`, fixed size, no pointers;
  layout pinned by const asserts in shared (Lane 1 telemetry precedent)
  and host tests.
- Shell slot grants recorded in the slot canon;
  `tools/check-cspace-slots.sh` updated in the same change.

### Test strategy

- Host (r01a): ABI twin parity + density (existing gate), struct
  layout asserts, handler decision pins (READ accepted, WRITE-only
  cap refused for query, reserved-nonzero refused, isolation exception
  present for query and *absent* for snapshot/control — negative pins),
  shell rendering from fabricated `ThreadInfoAbi` rows (state names,
  refusal rows omitted, generation-change row handling).
- Fixtures: serial markers for grant success/refusal at shell setup;
  anchored-marker discipline (Lane 9 wave47) applies to any new
  marker.
- Guest: only claimable after a real boot (Lane 6 TCG); until then
  TESTED at most, `ps` output in a guest is code-proven only. The
  first-boot harness should eventually capture a `ps` transcript as
  INTERACTIVELY VALIDATED evidence — not before.

### Staged order

1. `SYS_TCB_QUERY` + `ThreadInfoAbi` + handler + host pins (no shell
   change; query exercisable from init validation threads).
2. Init grants READ caps into shell slots 16..=31 + slot canon +
   serial markers; `ps` renders live rows with static role names.
3. `cap`: live radix via existing syscall; then
   `SYS_CSPACE_SLOT_QUERY` + live slot probing.
4. Phase 2 naming (`SYS_TCB_SET_NAME`) only if role-name drift ever
   bites; retire static names then.

### Risks / open decisions for the architect

- **Curated vs complete:** `ps` shows init's chosen system threads,
  not every thread (validation threads, agents' workers excluded
  unless granted). This is a feature (least privilege) but must be
  labelled "system threads" honestly — it already is.
- **Slot budget:** shell root radix 6 = 64 slots; 16 grants fit with
  headroom. If the system-thread set outgrows 16, radix or slot range
  is a deliberate canon change, not a silent overflow.
- **Info disclosure scope:** priority/state/cpu of system threads to
  the shell is accepted by this design; if a future untrusted shell
  variant appears, grants are the revocation point (revoke the READ
  caps, `ps` degrades to refusals).
- **Name authority:** phase-1 names are init-known text; a renamed or
  respawned thread can make a label wrong while tid/state stay true.
  Generation in the row mitigates silent confusion; phase 2 removes it.

## 6. Implementation plan — `SYS_TCB_QUERY = 51`, staged

Prep-2 addendum (base `73e45147b`). Design only; no code in this
document. Every "existing" claim below was re-verified in this tree at
that SHA. Stage boundaries are chosen so each stage lands green on its
own, is independently revertible, and never leaves a half-granted shell
or a syscall number without a handler.

### 6.0 Ground truth the plan is built on

- ABI twins: `kernel/src/syscall/abi.rs:85` and
  `shared/src/syscall_abi.rs:153` both end at `SYS_EXIT_WAIT = 50`;
  numbering dense 0..=50. `tools/check-abi-freeze.sh` enforces identical
  `SYS_*` name sets and values across the twins, kernel density from 0,
  INV-POSIX verb ban, and wrapper↔number sync for
  `libveridian/src/syscalls.rs` (subset check; unwrapped numbers are
  allowed). The shared twin also carries the register-map table
  (`shared/src/syscall_abi.rs:55-68`) that must gain a row.
- Precedent handler: `SYS_TCB_FAULT_GET_SNAPSHOT`
  (`kernel/src/syscall/mod.rs:2639`) — `lookup_typed_cptr(rdi, Tcb,
  READ)`, reserved `rdx/r10/r8/r9/r12` must be zero,
  `bound_tcb_identity` + generation re-check inside
  `scheduler::with_tcb_mut`, `dying` refusal, copy-out via
  `write_fault_snapshot_output` (`kernel/src/syscall/helpers.rs:430`)
  under `lock_page_table_edit()`, `0`/`u64::MAX`. Its isolation leg is
  `ensure_tcb_target_isolation(caller_root, target_root, &cap)`
  (`helpers.rs:237`): same root or REVOKE.
- Identity binding already exists and is stale-safe:
  `bound_tcb_identity` (`helpers.rs:342`) resolves cap → bound thread
  index + generation and refuses if the slot's current generation
  differs. Query reuses it verbatim; no new identity machinery.
- Live fields: `Tcb` (`kernel/src/sched/tcb.rs:152`) — `tid`,
  `priority: u8`, `state: ThreadState` (closed `repr(u8)` 0..=9,
  `kernel/src/sched/lifetime.rs:18`), `assigned_cpu: u8`,
  `generation: u64`, `name: [u8; 32]` + `name_len` (never populated),
  `dying: bool`.
- Shell root: retyped radix 6 at `CPTR_SHELL_CSPACE_ROOT = 2001`
  (`init/src/main.rs:4562,6464`), self-copy slot 0, wait/signal notifs
  slots 10/11 (`CHILD_SRV_WAIT_NOTIF_SLOT`/`CHILD_SRV_SIGNAL_NOTIF_SLOT`,
  canon S3 in `tools/check-cspace-slots.sh`), VFS grant slots 12/13
  minted WRITE-only/READ-only badge 0 in `Step::GrantShellCap`
  (`init/src/main.rs:2536`) with the wave41 partial-grant revoke
  cleanup. Slots 16..=31 are free in this root today.
- Grant mechanism precedent: `cnode_mint(src, dest_root, dest_slot,
  rights, badge)` as used for the VFS grant and server locals; parents
  keep ALL rights, children hold reduced rights and no GRANT.
- System-thread TCB cptrs init holds: `CPTR_AI_TCB = 86`,
  `CPTR_KB_TCB = 93`, `CPTR_SHMEM_TCB = 95` (`init/src/runtime.rs:112-123`),
  `CPTR_CON_TCB = 1000`, `CPTR_SHELL_TCB = 2000`
  (`init/src/main.rs:4553,4562`), `CPTR_VFS_TCB = 2100`
  (`init/src/vfs_boot.rs:99`). Init-tx/init-rx are the bootstrap
  threads themselves; whether init holds mintable TCB caps for them is
  a stage-2 verification item, not an assumption (see §6.3).
- `ps` arm today (`init/src/main.rs:5821`, this tree): fully hardcoded
  rows including idle×4 and TID/PRIO values Lane 1 showed are
  `tcb_create` user-args, not priorities. Lane 1's honesty relabel is
  on `orch47/lane1`, not in this tree; integration order must not
  regress it (§6.5).
- Init-side wrapper precedent: `tcb_fault_get_snapshot`
  (`init/src/runtime.rs:438`) — `syscall7(SYS_*, cptr, out_ptr, 0,0,0,0,0)`
  with the number imported from the shared twin by symbol.

### 6.1 Stage 1 — ABI twins + kernel handler + host pins (no shell change)

Files, in one commit:

1. `kernel/src/syscall/abi.rs`: append `pub const SYS_TCB_QUERY: u64 =
   51;` after `SYS_EXIT_WAIT`, with the register contract in the doc
   comment (RDI = TCB cptr READ, RSI = out_ptr `*mut ThreadInfoAbi`,
   RDX/R10/R8/R9/R12 reserved zero, returns 0/`u64::MAX`).
2. `shared/src/syscall_abi.rs`: same const, register-map table row,
   and `ThreadInfoAbi` next to `FaultSnapshotAbi` (line 199):
   `#[repr(C)]`, fields `tid, generation, state, priority,
   assigned_cpu: u64`, `name: [u8; 32]`, `name_len: u64` — 80 bytes,
   align 8. Const asserts: size 80, align 8, field offsets
   0/8/16/24/32/40/72 (Lane 1 telemetry-assert precedent). Doc comment
   states: `state` is the `ThreadState` discriminant 0..=9,
   `name_len == 0` until `SYS_TCB_SET_NAME` (phase 2, §5) lands, and
   the struct is append-only (new fields only at the end, size bump is
   an ABI change).
3. `kernel/src/syscall/mod.rs`: dispatch arm `SYS_TCB_QUERY` beside
   `SYS_TCB_FAULT_GET_SNAPSHOT`, same shape with exactly two
   deliberate deltas, both commented as decisions:
   - **No `ensure_tcb_target_isolation` call.** In its place a named
     comment: query is the single pinned cross-root READ exception;
     returned fields are non-sensitive by construction (no registers,
     fault data, roots, or IPC state beyond coarse `ThreadState`);
     REVOKE is never required and never granted for this. The handler
     must not call `thread_cspace_root_id` at all, so there is no
     half-isolation to drift.
   - **Snapshot read under `with_tcb_mut`**: refuse (`None`) on
     generation mismatch or `dying`, exactly as the snapshot handler;
     otherwise copy `tid/generation/state as u64/priority as
     u64/assigned_cpu as u64/name/name_len as u64` into a
     `ThreadInfoAbi`. `name_len` clamped to 32 defensively even though
     no writer exists yet.
   Reserved-nonzero, bad cap, wrong type, insufficient rights
   (WRITE-only cap must refuse: `lookup_typed_cptr(..., READ)` — note
   this means a cap holding WRITE but not READ cannot query; grants in
   stage 2 are READ-only, and init's own ALL-rights parents also pass),
   unbound/stale identity, null/bad out_ptr: all `u64::MAX`, no
   partial copy-out. Copy-out via a new
   `write_thread_info_output` in `helpers.rs` mirroring
   `write_fault_snapshot_output` (null check, byte slice,
   `copy_to_user`), called under `lock_page_table_edit()` with the
   guard dropped before logging, same as the precedent.
4. `init/src/runtime.rs`: `tcb_query(cptr, out: &mut ThreadInfoAbi)`
   wrapper mirroring `tcb_fault_get_snapshot`, number by symbol from
   the shared twin. No caller yet except stage-1 validation use
   (below); dead-code warning handled the same way other unused
   runtime wrappers are, or the wrapper lands in stage 2 — decide at
   implementation time, do not suppress warnings silently.
5. Optional `libveridian/src/syscalls.rs` wrapper: only if a
   libveridian consumer is planned; the gate allows unwrapped numbers.
   Default: skip in stage 1, add when an agent needs it.

Host pins (r01a, new file `lane3_wave48_tcb_query_pins.rs` or the
lane's current pin-file convention, registered in
`kernel/tests/r01a-host/src/lib.rs`):

- Twin parity/density is the existing gate; pin `SYS_TCB_QUERY == 51`
  in both twins and that 51 is the dense successor of 50.
- Handler decision pins (source-shape, following existing pin style):
  READ lookup present, WRITE lookup absent in the arm; reserved-zero
  check covers exactly `rdx/r10/r8/r9/r12`; generation+dying refusal
  inside `with_tcb_mut`; copy-out under edit lock; and the negative
  pair — `ensure_tcb_target_isolation` **absent** from the query arm
  and **present** in snapshot/control arms (the asymmetry pin §2
  requires; a future refactor that "helpfully" adds isolation to
  query, or drops it from snapshot, goes red).
- `ThreadInfoAbi` layout asserts exercised host-side (size/offsets/
  align), `name_len` clamp pin if the clamp is a named helper.
- Behavioural host test if the harness can drive the handler decision
  core; if the handler is not host-callable (precedent: snapshot
  handler is pin-tested, not unit-driven), say so in the commit and
  rely on pins + stage-2 guest markers. Do not fabricate a behavioural
  test the harness cannot run.

Gates for stage 1: `tools/check-abi-freeze.sh`,
`tools/check-cspace-slots.sh` (unchanged, must stay green), r01a
filtered pins + full suite at integration, kernel bare-metal check.
Rollback: revert the one commit; number 51 becomes unassigned again
only if nothing shipped with it — once any guest binary calls 51, the
number is burned and rollback means handler-returns-MAX, never reuse.

### 6.2 Stage 2 — init grants into shell slots 16..=31 + slot canon

Precondition check first (evidence, not assumption): enumerate which
system threads init actually holds mintable TCB caps for at shell-setup
time. Known cptrs (§6.0): AI 86, KB 93, shmem 95, console 1000, shell
2000, VFS 2100 — but VFS spawn happens in the `vfs_boot` step machine
and AI/KB spawn order relative to shell setup must be read, not
guessed. Init-tx/init-rx/idle may have no mintable TCB cap in init's
root at all; if so they are simply absent from the curated set and
`ps` labelling must not claim them. The grant table is built from
what is verified, in this order of preference: interactive_shell,
console_server, keyboard_driver, vfs_server, ai_daemon, shmem,
init-tx, init-rx. Cap the table at 16 rows (slots 16..=31).

Implementation:

1. Slot canon: define the range once, symbolically —
   `SHELL_PS_TCB_BASE_SLOT = 16`, `SHELL_PS_TCB_MAX = 16` — in the
   same canon home the shell slots already use (S3 lives in
   `init/src/runtime.rs`; VFS shell slots live in `init/src/vfs_boot.rs`;
   pick one home and say why; recommendation: `runtime.rs` beside S3,
   since these are shell-root slots, not VFS slots). Extend
   `tools/check-cspace-slots.sh` with a new canon section (S4):
   base/max values pinned, range disjoint from 0/10/11/12/13 and
   inside radix-6 capacity (16+16 ≤ 64), every use symbolic, no raw
   16..=31 literals in mint dest or shell query position. The gate's
   header comment gains the S4 paragraph in the same change.
2. Grant code in shell setup (`init/src/main.rs`, after shell root
   retype + notif copies, before shell `tcb_start`; exact anchor read
   at implementation time): for each `(role, parent_cptr)` row,
   `cnode_mint(parent_cptr, CPTR_SHELL_CSPACE_ROOT, 16 + i,
   CAP_RIGHT_READ, 0)`. Badge 0 (identity is the slot, not the badge;
   no badge discipline needed because the shell cannot delegate —
   no GRANT in the mint, and mint/copy from a READ-only cap cannot
   amplify). Fail-closed per row, not per table: a refused mint
   leaves that slot empty, logs one anchored serial line
   (`[init] ps grant <role> refused` — exact string pinned by
   fixture), and shell start proceeds. A refused grant must never
   block shell start and never be retried into a different slot
   (slot↔role mapping is the contract the shell renders from).
   Partial-table state is therefore normal and renderable.
   Timing constraint: grants for threads spawned after shell setup
   (VFS server, AI daemon depending on order) either move shell start
   after those spawns, or grant in two phases with the shell started
   last. Read the actual spawn order first; do not start the shell
   and then mint into its root while it runs unless a pin proves the
   shell cannot observe a half-built table mid-`ps` (it can: query
   refusal on empty slot renders as omitted row, which is safe — but
   the simpler contract is grants-complete-before-start; prefer it).
3. Revocation story (document in code comment): init keeps the ALL-
   rights parents; revoking a parent cascades through the CDT and
   removes the shell's READ child (wave41 precedent). No new revoke
   path needed. Thread death: cap stays, `bound_tcb_identity` refuses
   on generation mismatch, row omits — no dangling-data path.
4. Serial markers: one line per grant outcome or one summary line
   (`[init] ps grants: N/16`) — summary preferred, anchored, fixture
   added under Lane 9's anchored-marker discipline. Marker text is
   evidence; do not emit it before the mints actually ran.

Gates: `check-cspace-slots.sh` (new S4), r01a pins for grant shape
(READ-only, badge 0, symbolic slots, fail-closed-per-row, no GRANT),
init bare-metal build, serial fixture. Rollback: revert grants +
canon; shell `ps` (stage 3) must already tolerate all-refusals, so
stage 2 rollback after stage 3 lands degrades `ps` to header-only,
never breaks the shell.

### 6.3 Stage 3 — shell `ps` rendering

Files: `init/src/main.rs` `ps` arm (and Lane 1's shell modules if
integration has landed them by then — coordinate, do not fork the
rendering logic).

1. Replace hardcoded rows with: header (`System threads (live):` or
   Lane 1's honest labelling updated to match reality — curated set,
   names init-known until phase 2), column line
   `TID GEN PRIO STATE CPU NAME`, then per slot 16..=31: query into a
   stack `ThreadInfoAbi`; on refusal omit the row; on success render
   tid/gen/prio/state-name/cpu + static role label for that slot. State
   names: closed match on 0..=9 (`Inactive/Ready/Running/BlkSend/
   BlkRecv/BlkNotif/Suspended/Faulted/BlkExcept/SwitchingOut`), unknown
   discriminant renders `?` + number, never panics, never guesses.
2. Rendering helpers host-testable where the shell code structure
   allows (fabricated `ThreadInfoAbi` rows → exact output lines,
   refusal omission, unknown-state row, generation shown — architect
   decision 2026-12-13: include generation in v1 `ps` output as a
   `GEN` column, so a respawned thread is visibly distinct from its
   predecessor under the same static role label). Census anchors: Lane 1's
   help/ps pins and write-call counts will flip; flip them in the
   same change with the reason recorded, per lane convention.
3. Empty-table behaviour: if every query refuses (grants absent —
   stage 2 rolled back, or all threads dead), print header + one
   honest line (`no thread grants`), never the old static rows.
   The static table is deleted, not kept as fallback: a fallback that
   fabricates rows is exactly the dishonesty Lane 1 removed.
4. `cap` arm in the same stage or immediately after: live radix via
   existing `SYS_CSPACE_ROOT_RADIX` (verify number/wrapper at
   implementation time) replacing the hardcoded "(radix 6)" claim;
   slot list gains the 16..=31 ps-grant range as one line. Per-slot
   probing (`SYS_CSPACE_SLOT_QUERY = 53`) stays a separate stage
   (§5 stage 3b) — do not bundle a second new syscall into the `ps`
   change.

Gates: r01a shell pins + rendering tests, init build, serial fixture
for any marker change. Guest claim: none until a TCG boot captures a
real `ps` transcript (Lane 6 harness); until then TESTED at most.

### 6.4 Stage 4 — phase 2 (separate decisions, not bundled)

- `SYS_TCB_SET_NAME = 52`: WRITE-gated, isolation-enforced, ≤32-byte
  copy into `Tcb.name`/`name_len`, init names threads after
  `tcb_create`; then `ps` prefers kernel name when `name_len > 0` and
  the static role table retires. Own ABI commit, own pins (WRITE-only,
  cross-root refusal, length cap, NUL/control-byte policy — decide
  explicitly; recommendation: printable ASCII + `-`/`_`, refuse
  otherwise, mirroring VFS path control-byte refusal).
- `SYS_CSPACE_SLOT_QUERY = 53`: own-root only, `{cap_type, rights,
  badge}` out-struct, empty-slot refusal distinct from bad-slot
  refusal only if the distinction leaks nothing (it is the caller's
  own root; either is safe — pick one and pin it).
- Neither number is reserved by stage 1; if another lane needs 52/53
  first, this plan renumbers. Numbers are allocated at landing, not
  by design docs.

### 6.5 Integration and ordering constraints

- Lane 1 `ps`/`cap` honesty work (`orch47/lane1`) and this plan touch
  the same arms. Land Lane 1 first (honest static), then stage 3
  replaces rendering on top; or stage 3 author rebases onto Lane 1's
  text. Never merge a `ps` that prints invented rows again.
- Lane 7 review required at stage 1 (isolation exception) and stage 2
  (grant table): the exception is one handler, named and pinned;
  grants are READ-only, badge 0, no GRANT, curated list reviewed
  row by row. Authority delta statement for the commit: shell gains
  read-only visibility of tid/prio/state/cpu for ≤16 init-chosen
  threads; no control, no delegation, revocable via parent revoke.
- Lane 8 verification: negative pins are the deliverable — snapshot
  and every control op still refuse cross-root READ-only caps after
  stage 1; query refuses WRITE-only, reserved-nonzero, stale
  generation, dying thread, bad out_ptr.
- Census flips expected: ABI count 51→52 numbers (gate text, any
  pin counting SYS_*), r01a total +new pins, serial fixtures if
  markers added, slot-canon gate S4. Each flip in the same commit as
  its cause.
- Boot evidence order: stage 1+2+3 can land host-TESTED; the first
  guest `ps` transcript comes from Lane 6's TCG harness after the
  SYS_RETYPE bootstrap blocker clears, and only then is `ps`
  BOOTED/INTERACTIVELY VALIDATED. Do not let the design's existence
  upgrade any claim.

### 6.6 Architect decisions (ruled 2026-12-13)

Recommendations accepted; no open decision blocks stages 1–3.

1. **Grant table: curated system threads.** Membership is the
   init-chosen system-thread set (preference order in §6.2:
   interactive_shell, console_server, keyboard_driver, vfs_server,
   ai_daemon, shmem, init-tx, init-rx), capped at 16 rows in slots
   16..=31, built only from mintable TCB caps verified at stage-2
   precondition evidence. Threads without a verified mintable cap are
   absent, and `ps` labelling must not claim them; validation threads
   and agents' workers are excluded unless a future grant-table change
   adds them deliberately.
2. **Canon S4 in `tools/check-cspace-slots.sh`.** `SHELL_PS_TCB_*`
   constants live in `init/src/runtime.rs` beside S3; the gate gains
   section S4 pinning base/max, disjointness from 0/10/11/12/13,
   radix-6 capacity, and symbolic use — and S4 also pins the shell's
   existing 0/10/11/12/13 as one shell-root map, one gate section, so
   future slot collisions go red in one place.
3. **Generation included.** `ThreadInfoAbi.generation` is rendered in
   v1 `ps` output as a `GEN` column (§6.3), not omitted: a respawned
   thread under the same static role label must be visibly distinct
   from its predecessor.
4. **`SYS_TCB_SET_NAME = 52` / `SYS_CSPACE_SLOT_QUERY = 53` deferred
   post-Alpha.** Neither lands before Native Alpha; numbers are not
   reserved by this plan and are allocated at landing if another lane
   needs them first. Phase-1 names stay init-known static labels,
   honestly marked, with generation (decision 3) as the confusion
   guard until set-name is reconsidered on observed label drift.

## 7. Prep-3 — scheduler / AI-policy interaction and stale generations

Prep-3 addendum (base `c73fa970d`). Design only; no code in this
document. This section records how the proposed `SYS_TCB_QUERY` (§6)
interacts with the scheduler and the AI policy plane as they exist in
this tree, and pins the stale-generation semantics the implementation
must preserve. Every "existing" claim was verified in-tree at that SHA.

### 7.0 Ground truth

- **Priority model.** 256 levels, `0` lowest, `255` highest
  (`kernel/src/sched/tcb.rs:178`), default `128`, idle `0`, per-core
  ready queues with round-robin inside a level
  (`kernel/src/sched/scheduler.rs:1-3,22`). `PRIO` in `ps` is this
  `Tcb.priority` byte, nothing else: not a timeslice, not a budget,
  not an effective/inherited priority (no priority inheritance exists
  in this tree to report).
- **Priority mutation paths.** `SYS_TCB_SET_PRIORITY` (WRITE TCB cap,
  isolation-enforced) calls `set_thread_priority_identity` and then
  mirrors the value into the cap object's stored priority.
  `SYS_TCB_BIND_CURRENT`/`SYS_TCB_BIND_THREAD` do the reverse: binding
  applies the cap object's stored priority to the scheduler TCB.
  `SYS_POLICY_INJECT` (WRITE Policy cap) calls
  `set_thread_priority_identity` with `min(old, priority_cap)` and does
  **not** update the cap-object mirror. Consequence: the scheduler
  `Tcb.priority` is the only authoritative value; the cap-object copy
  can be stale after a policy injection, and a later rebind would
  re-apply that stale value, silently undoing the cap. Query must read
  the scheduler TCB (as §6.1 specifies), never the cap object, and
  the mirror divergence is a pre-existing defect to fix or pin at
  implementation time — `ps` must not become a second reader of the
  stale copy.
- **Requeue semantics.** `set_thread_priority_identity`
  (`scheduler.rs:2733`) revalidates `(index, generation, !dying)`
  under the thread lock, then under queue+thread locks; it requeues
  only if the thread is `Ready`. A `Running` thread keeps running at
  its new priority until the next reschedule decision; a blocked
  thread's new priority takes effect when it next becomes Ready.
  `ps` therefore reports the *configured* priority at query instant,
  which may not yet have influenced placement. That is correct `ps`
  semantics; do not render it as "effective priority".
- **Budget/period is a separate axis, not in `ThreadInfoAbi` v1.**
  `SchedContext` (`kernel/src/sched/sc.rs`) defaults to
  budget=period=1000 (microseconds in `tick_elapsed`), replenished at
  period boundaries; exhaustion preempts only if another thread is
  ready. `ps` v1 deliberately does not expose budget/remaining:
  `remaining` changes every tick, so a rendered value would be noise,
  and the curated-grant disclosure argument (§2) was made for
  tid/prio/state/cpu only. Consequence to document in the shell
  header/help: a thread can look unremarkable in `ps` while being
  budget-throttled by policy. Adding budget fields later is an
  append-only `ThreadInfoAbi` extension plus a fresh disclosure
  decision, not a silent widening.
- **AI daemon behaviour today.** `ai_daemon_entry`
  (`init/src/main.rs:3373`) polls telemetry; every 10000 context
  switches it may migrate `RX_TID` to the least-loaded core
  (`SYS_TCB_MIGRATE`, Policy cap) and unconditionally injects
  `PolicyRules { target_tid: rx_tid, new_budget: 5, new_period: 10,
  priority_cap: 150 }`. Three interactions with `ps` follow:
  1. `priority_cap` only ever lowers (`min(old, cap)`); with the
     default priority 128 the cap 150 is a no-op, and no path in the
     daemon ever raises priority back. A `PRIO` drop observed in `ps`
     after policy injection is sticky until an explicit
     `SYS_TCB_SET_PRIORITY` (or the stale-mirror rebind above).
  2. The budget injection is drastic relative to defaults
     (5/10 vs 1000/1000, with `remaining` clamped to the new budget
     and `period_start` not reset). The visible `ps` symptom is
     state/cpu churn of the receiver thread, not a PRIO change;
     operators must not read `ps` as a policy-effectiveness meter.
  3. Migration changes `assigned_cpu` only for a non-running Ready
     thread (or via the self-migration request path); `CPU` in `ps`
     is `assigned_cpu` at query instant and can legitimately differ
     between two consecutive `ps` runs with no error implied.
- **Policy targeting is by TID, not by identity — known ABA window.**
  `sys_policy_inject` and `SYS_TCB_MIGRATE` resolve
  `thread_idx_by_tid(target_tid)` (which locks and releases each slot
  while scanning) and then act on the returned index. TIDs are
  monotonic from `NEXT_TID` (`tcb.rs:305`) and generations monotonic
  from `NEXT_GENERATION` (`tcb.rs:309`), so a dead thread's TID is
  never reissued short of `u64` wrap — the daemon cannot hit a
  *different* thread with the same TID. But the index can be recycled
  between the scan and the subsequent lock: `sys_policy_inject` does
  not re-check `entry.tcb.tid == target_tid` (nor `!dying`) under the
  lock before mutating `sched_ctx`, so in that window it can apply
  budget/period to a new occupant, and if the occupant is dying the
  priority leg then refuses after the budget leg already landed —
  partial application with an error return. It also returns `Ok`
  silently if the slot is empty at lock time. This is a pre-existing
  policy-plane defect, not caused by query; it is recorded here
  because `ps` will make its symptoms visible (wrong thread throttled,
  GEN changed under a role label) and because the fix shape is the
  same identity discipline query already mandates: resolve
  `(index, generation)` once, revalidate tid+generation+`!dying`
  under the lock, mutate budget and priority as one checked unit or
  refuse before any mutation. Wave48 should fix or explicitly pin
  this before claiming policy/`ps` coherence; query implementation
  must not copy the tid-only pattern.
- **Generation allocation.** Every real `Tcb::new` takes a fresh
  generation from `NEXT_GENERATION` starting at 1; placeholder slots
  have TID 0 and are invisible to `thread_idx_by_tid`. Generation is
  therefore a per-occupant identity, not a per-role or per-slot
  counter: two successive occupants of one slot have unrelated,
  increasing generations, and `GEN` values are comparable only for
  equality/change, never as an age or restart count for a role.

### 7.1 Stale-generation semantics for query and rendering

The grant in the shell root is a READ child of init's TCB cap object,
whose bound identity is `(index, generation)` (`bound_tcb_identity`,
`kernel/src/syscall/helpers.rs:342`). The semantics to implement and
pin, case by case:

1. **Thread dies, slot empty.** `bound_tcb_identity` refuses
   (generation no longer current) or the handler's `with_tcb_mut`
   re-check refuses. Query returns `u64::MAX`, no partial copy-out,
   shell omits the row. Never render the last known row.
2. **Thread dies, slot recycled by a new thread.** New occupant has a
   new TID and a new generation; the bound identity still names the
   old generation, so query refuses exactly as in case 1. The shell
   must not see the new occupant under the old role label. This is
   the core ABA guarantee and needs a negative pin: grant → kill →
   respawn into the same slot → query refuses, row omitted.
3. **Role respawned as a new TCB object.** Init's new parent cap is a
   different object; the shell's old READ child still points at the
   old object and keeps refusing. `ps` shows the role absent until
   init re-grants into the same shell slot. There is no automatic
   re-grant in v1 (init is not a long-lived server, §4); a respawned
   system thread being invisible in `ps` is honest degradation, and
   the header's curated-set labelling (§6.6 decision 1) must not
   claim completeness. If respawn becomes routine, re-grant is a
   lifecycle design (who mints, when, badge/slot discipline), not a
   query change.
4. **Cap object rebound to a new identity.** A holder with WRITE +
   REVOKE can rebind the parent object (`SYS_TCB_BIND_THREAD`
   rebind leg); the shell's READ child then resolves to the new
   `(index, generation)` and query succeeds for a different thread
   under the same slot label. This is the one path where `GEN`
   visibly changes under a static role name — precisely why the
   architect ruled GEN into v1 output (§6.6 decision 3). The shell
   keeps no cross-invocation memory, so it cannot flag the change
   itself; GEN is evidence for the operator and for transcript
   comparison, not an in-shell alarm. Rebinding a granted parent is
   an init-side authority act and should be treated as a grant-table
   change (reviewed like one), not a routine operation.
5. **Death races the query.** Bound-identity check passes, then the
   thread dies before/during the handler: the `with_tcb_mut`
   generation+`dying` re-check (§6.1) refuses, no copy-out. Death
   *after* the snapshot copy but before copy-out to user is not an
   error: the returned row was true at the snapshot instant, which is
   the defined semantics of every row. State/prio/cpu may likewise
   change immediately after a successful query (policy injection,
   migration, blocking); `ps` is a sequence of per-thread instants,
   never a globally atomic table (§2), and rendering must not sort
   or annotate as if it were atomic (e.g. no "total ready" summary
   computed across rows).
6. **Dying but not yet reaped.** `dying == true` refuses even if the
   generation still matches, mirroring snapshot and
   `set_thread_priority_identity`. A thread in teardown is reported
   absent, not as a zombie row; `ThreadState` has no zombie state to
   render and inventing one in the shell would be fabrication.
7. **Generation wrap.** `NEXT_GENERATION` is a `u64` fetch-add; wrap
   to a previously bound generation is unreachable in practice and
   explicitly out of scope, same as TID wrap. No shell-side handling.
8. **Placeholder/reserved slots.** TID 0 placeholders never resolve
   through a bound identity (no cap binds to them); if a grant were
   ever minted against an unbound TCB object, query refuses
   ("not bound") and the row omits. Grant code must only mint from
   parents verified bound at stage-2 precondition time (§6.2).

### 7.2 Interaction rules and implementation pins

- Query is read-only and lock-light: it takes the thread lock once
  (snapshot copy) plus the copy-out edit lock, exactly like
  `FAULT_GET_SNAPSHOT`. It must not take core-queue locks, must not
  requeue, wake, migrate, or replenish budget, and must not be
  callable in a way that perturbs the scheduler it observes beyond
  ordinary syscall cost. Pin: handler contains no scheduler mutator
  call.
- Priority changes by policy or set-priority between grant and query
  are simply observed; there is no priority snapshot at grant time
  and no shell-side caching across `ps` invocations. Each `ps` run
  re-queries every slot.
- The AI daemon itself is a curated row (ai_daemon, §6.6): its own
  PRIO/state are queryable like any other, but query grants the shell
  no policy authority — the Policy cap stays with the daemon
  (slot-local, Lane 7 wave47), and READ TCB caps cannot inject,
  migrate, or set priority (all WRITE/Policy gated). Negative pins:
  shell READ cap refused by `SYS_TCB_SET_PRIORITY`,
  `SYS_POLICY_INJECT`, `SYS_TCB_MIGRATE`, and cross-root
  `FAULT_GET_SNAPSHOT`, while query succeeds — the full asymmetry
  table in one test file.
- If the policy ABA window (§7.0) is fixed in wave48, its pins belong
  with the policy handler, not query: tid revalidated under lock,
  dying refused before any `sched_ctx` mutation, empty slot is an
  error not silent `Ok`, budget+priority applied atomically or not
  at all. Until then, `ps` documentation must not claim the receiver
  thread's budget state from PRIO/STATE alone.
- Rendering pins to add in stage 3 (§6.3): refusal row omitted
  (cases 1/2/6), GEN column rendered verbatim, unknown state
  discriminant renders `?`, header labels curated set + init-known
  names, empty table prints the honest no-grants line. No row is
  ever rendered from cached or static data.

### 7.3 Open items carried forward

- Cap-object priority mirror divergence after policy injection
  (§7.0): fix by mirroring in `sys_policy_inject` (needs the bound
  cap object, which policy targeting by TID does not have — another
  argument for identity-based policy targeting) or by making bind
  not re-apply stored priority over a live thread. Decision needed
  before either is coded; `ps` correctness does not depend on it
  because query reads the scheduler TCB.
- Budget visibility in `ps`: deferred (§7.0); revisit only with a
  disclosure decision and an append-only ABI extension.
- Re-grant on role respawn (§7.1 case 3): deferred until respawn of
  curated system threads is a real lifecycle event, not a design
  hypothetical.
- Policy ABA/partial-application fix (§7.0): recommended wave48,
  owned by the policy plane, not by query stages 1–3; query must not
  be blocked on it, and must not inherit its pattern.

Status: design only, host-TESTED at most for the facts cited, nothing
BOOTED by this section. Guest `ps` claims still require the Lane 6
TCG transcript after stages 1–3 land.
