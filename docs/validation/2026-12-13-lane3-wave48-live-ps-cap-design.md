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
