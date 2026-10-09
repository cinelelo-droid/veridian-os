# AUDIT_LOADER_SPAWN -- lane w25-audit-loader-spawn

**RECORD-ONLY deep static audit** (zero production bytes) of the
loader/spawn path: how the kernel turns ELF bytes + spawn arguments
into a running task. Audited at `wave1/integration` tip
`84716871708f6bb758f62eab878382db00f69664` (the lane's original
base). The lane rebased onto the post-#775 tip `93aeb60b9` mid-lane
(audit-fault-entry PR #774 + fix-w25-sched-smp PR #775 landed);
junction conflicts union-resolved chronologically and all pinned
needles re-verified at the new tip -- the F-SCHED-4..9 heal touched
sched/scheduler.rs + arch/x86_64/{idt,interrupts,smp}.rs outside
this audit's anchored sites, so every finding's defected shape is
unchanged at the rebased tree.

**Verdict: 0c / 1M / 1m / 5n.** Seven spawn-side findings
(F-LS-1..7) survive the already-landed heals: fix-component-parser
(F-CP-1..7 mint-door heals), fix-untyped-retype (scrub + quota),
audit-loader (F-LD-1..5 init-path heals), and the ELF-audit lane's
parse surface. Findings carry P-class severity + confidence,
file:line anchors on the CURRENT tip, step-by-step failure
sequences. Assertion-level only.

## What the spawn surface actually is

There is no SYS_SPAWN syscall. A new task is minted by composing
doors (syscall/abi.rs dispatch comment at the door block):

- `SYS_TCB_CREATE` -- mints an Inactive thread bound to a TCB object;
  inherits the CALLER's cspace root + vspace root wholesale.
- `SYS_TCB_CONFIGURE` -- installs entry/stack/arg0/roots; may
  auto-provision a 1-page stack (deterministic per-idx VA, implied
  guard page); optional vspace override (registered-or-kernel only)
  and optional cspace-root override.
- `SYS_TCB_START` -- Ready transition (refuses dying / rip==0 /
  non-Inactive-or-Suspended).
- `SYS_VSPACE_CREATE` / `SYS_VSPACE_MAP_FRAME` / `RETYPE` --
  build the address space + object set the child runs on.
- `SYS_PROCESS_EXIT` / `SYS_TCB_DELETE` / cspace destroy -- the
  unwind half of the lifecycle.

Plus two kernel-side spawn legs:

- `loader::spawn_user_process` (main.rs:1953, non-`component-manifest`
  boot) -- init: PMM PML4 + `load_elf` + telemetry/inventory/stack
  maps + `create_root_cspace(SystemManager)` + 2-3 Ready init
  threads.
- `component::consumer::consume_collection_and_spawn` (main.rs:1894,
  `component-manifest` boot) -- manifest preflight (validate +
  pin-verify ALL frames) -> dep acyclicity/name/root uniqueness ->
  `spawn_component` per member (vspace -> minimal cspace ->
  register_vspace_record -> 4-page stack -> `load_elf` ->
  `create_user_thread` Ready) with reverse-acquisition unwind;
  runs pre-`scheduler::start()` (main.rs:1976).

## Findings

### F-LS-1 (M, confidence high): cspace-root override on SYS_TCB_CONFIGURE bypasses the GRANT delegation gate

`SYS_TCB_CONFIGURE` accepts `r8` = a CSpace-root override resolved
via `lookup_typed_cptr(frame.r8, CapType::CNode, CapRights::READ)`
(syscall/mod.rs:3278). The gate is `has_rights(READ)` -- no GRANT
check, no ownership check vs the caller's root. The chosen root is
then installed as the child's whole CSpace via
`configure_user_thread`'s `set_cspace(root_cap)`
(sched/scheduler.rs:4176-4220 region).

Every sibling delegation door enforces `resolve_source_grantable` --
`source_cap.has_right(CapRights::GRANT)` (cap/space.rs:3649+) --
because READ means "inspect/walk", GRANT means "may hand out".
TCB_CONFIGURE sidesteps that: a READ-right CNode cap to a foreign
root -- exactly what a reduced-rights mint hands out for
inspection/discovery -- authorizes spawning a thread INTO that
root. The child then exercises every cap in the foreign CSpace at
each cap's own full rights, and the
`delegation_binding_gate` (device-binding propagation) applied on
COPY/MINT is never consulted.

Failure sequence:

1. Service S holds capability set {C} in root R; S mints R into
   init's cspace with rights stripped to READ (inspection grant).
2. Init (any WRITE-TCB holder): `SYS_TCB_CREATE` -> Inactive child.
3. `SYS_TCB_CONFIGURE` r8 = the READ-minted R -> child.cspace_root
   = R.
4. `SYS_TCB_START` -> child runs with full exercise of {C} -- caps
   the delegation gate would have refused to hand over.

Healed shape: the r8 decode requires GRANT (or an explicit
owner/delegation gate equivalent to `resolve_source_grantable`).

### F-LS-2 (m, confidence high): declared grant/runtime/isolation policy dead-on-arrival at spawn

`spawn_component` consumes only `spec.identity` + `spec.abi`; the
comment at consumer.rs:653-657 defers the rest to a "Phase-6 mint
leg". Concretely, the bytes the manifest parser validates and
`validate_declared_grants` bounds -- `spec.grants` (capability
requests), `spec.runtime` (memory/cpu/storage limits),
`spec.isolation` (domain id) -- travel on the
`CollectionSpawnEntry` and are then never read. Meanwhile the
component is armed with `create_minimal_root_cspace`
(cap/space.rs:14728 -> create_root_cspace(Minimal) at :2924): a
self-CNode with ALL rights plus a `BOOTSTRAP_UNTYPED_ORDER` = 4 MiB
bootstrap Untyped with ALL rights (:159, :2947-2953).

Consequences, both directions:

- Wider than declared: a member declaring zero capability requests
  still receives a retypeable Untyped -> mints TCB / Endpoint /
  CNode / Frame / Notification caps at will (spawn + IPC authority
  it never declared).
- Narrower than declared: a member requesting, e.g., a service
  endpoint or device window gets nothing -- declared grants are
  inert, so the declared function cannot be satisfied.
- `validate_memory_quota` / `validate_ipc_allowlist_consistency`
  (component/validator.rs) are validated but unwired -- declared
  limits are never enforced at install.

Healed shape: the mint leg installs exactly the declared grant set
(and enforces declared runtime limits), or the doc of record states
the minimal root is the spawn contract and the request surface is
documentation-only.

### F-LS-3 (n, confidence high): init spawn discards the vspace-registration result

`loader/mod.rs:287` calls
`crate::mm::vmm::register_vspace_record(pml4_frame,
cspace_root.object_handle(), 0)` and drops the return. The
component twin checks and unwinds on `None`
(consumer.rs:696-708). A full registry / tombstone leaves init's
root `NeverRegistered` -- every stored-root door (map-frame,
configure-vspace arms) then silently refuses init's own vspace ops
with no log and no unwind. Fail-closed downstream, asymmetric with
the checked twin. Healed shape: checked + unwound, or a loud log
matching the component path.

### F-LS-4 (n, confidence medium): init spawn's post-load legs panic on mid-spawn exhaustion

`spawn_user_process` arms the vspace incrementally and `.expect`s
every late leg: PMM stack alloc + map inside `map_user_stack`
(loader/mod.rs:56-73), telemetry map (:158-164), inventory publish
alloc (loader/inventory.rs:22-25 region), `create_root_cspace`
(:275-277), `create_user_thread` (:309-320). A PMM / CNode-pool /
registry exhaustion at any of these leaves a half-armed vspace
(ELF + initramfs + stacks + inventory mapped, no thread) -- panic
halts boot, so the residue is availability-only, but the shape
diverges from both F-LD-5's honest-error convention inside
`load_elf` and the consumer's transaction-complete `unwind_spawn`.
Healed shape: honest error + unwind, or a single in-order commit
point.

### F-LS-5 (n, confidence high): component-table registration is ephemeral -- BootSet is dropped at boot

`consume_collection_and_spawn` returns the `BootSet` of
`BootedComponent {name, thread_idx, cspace_root, vspace_root,
vspace_generation}` records; main.rs:1898-1900 logs
`[CM] booted N component(s)` and drops it. No persistent
kernel-side component registry survives: later lifecycle
operations (destroy/update-by-name, the `component/lifecycle/**`
revision paths) have no live handle anchor -- "component table
registration vs cap mint vs thread start ordering" ends in the
registration being discarded. Honest caveat: the S3a increment
comment trail discloses bring-up state, so this is a
management-plane gap rather than a silent bug.

### F-LS-6 (n, confidence medium): IPC-buffer / notification bindings resolve the CPtr in the TARGET's root

`SYS_TCB_SET_IPC_BUFFER` (syscall/mod.rs:2887+) and the
bind-notification door resolve the frame / notification CPtr via
`resolve_ipc_buffer_frame(target_root.id, frame.rsi)` -- inside the
TARGET's cspace, not the caller's. A manager holding only
TCB-WRITE on the victim (plus same-root or REVOKE for the target
isolation gate) can repoint the victim's IPC buffer at ANY
Frame cap the victim holds with READ|WRITE
(cap/space.rs:13715-13743) -- including victim frames whose vspace
mappings are read-only -- and kernel IPC delivery then writes
payload bytes into that phys via the direct map, bypassing the
victim's PTE permissions. Within manager authority on the thread
axis (the same holder can kill/suspend/configure), but it is a
frame-level memory write the TCB-WRITE contract does not name, and
the binding records no badge/owner for later audit. Healed shape:
the frame cap must live in the caller's root (with GRANT), or the
binding records provenance.

### F-LS-7 (n, confidence high): SYS_TCB_CREATE inherits the caller's roots wholesale -- spawn default is maximal sharing

`SYS_TCB_CREATE` -> `create_managed_user_thread` clones the
CALLER's cspace root cap and vspace root into the child
(sched/scheduler.rs:1867+ region; door at syscall/mod.rs:2304+).
The door set never requires the caller to give the child fresh
roots: `TCB_CONFIGURE` with r10==0 keeps the inherited vspace and
r8==0 keeps the inherited cspace, after which `TCB_START` runs the
child inside the parent's complete authority set forever. That is
the documented "same-address-space thread" primitive, but as a
SPAWN argument it means the default construction confers the
parent's whole cap set -- a component-spawn caller that forgets
the override silently produces a same-authority sibling instead
of an isolated child. Healed shape: START refuses a
never-reconfigured root pair, or the doc of record states the
inherit-then-restrict order is mandatory.

## Coverage / limitations

Deep-walked (byte-read, all production lines traced) -- the
11-file spine totals 5,741 lines:

| File | Lines | Notes |
|---|---|---|
| kernel/src/loader/elf.rs | 466 | all classes healed pre-lane |
| kernel/src/loader/inventory.rs | 77 | publish gate |
| kernel/src/loader/inventory_fill.rs | 158 | truncation fail-closed |
| kernel/src/loader/mod.rs | 326 | init spawn legs |
| kernel/src/component/consumer.rs | 1728 | manifest preflight + spawn_component + unwind |
| kernel/src/component/collection.rs | 241 | member collection |
| kernel/src/component/ustar.rs | 165 | member name lookup |
| kernel/src/component/validator.rs | 567 | declared-grant + quota gates (unwired leg found) |
| kernel/src/component/lifecycle/mod.rs | 354 | revision entry points |
| kernel/src/component/lifecycle/revision_delta.rs | 1001 | delta/rename surface |
| kernel/src/syscall/helpers.rs | 658 | root/cptr/vspace decode helpers |

Partial / enumerated (door arms + named regions traced, whole file
not deep-walked): kernel/src/syscall/mod.rs (spawn/mint/lifecycle
door arms ~2288-4522, fault doors ~5801-6291, exit-status +
notification + process-exit arms), kernel/src/syscall/abi.rs
(dispatch), kernel/src/cap/space.rs (root profiles :2924-2960+,
create_minimal_root_cspace :14728, retype_into_slot :3161,
mint/copy gates :3853-3930, resolve_ipc_buffer_frame :13715,
caller_has_tcb_write_cap_for_vspace :14225), kernel/src/sched/
{scheduler.rs,tcb.rs} (create/configure/start/delete, provisioned-
stack release, pending-exit), kernel/src/mm/vmm.rs
(create_new_vspace :1847+, registry + bind-pending + destroy +
reclaim arms), kernel/src/main.rs (spawn call sites :1860-1976),
kernel/src/cap/{cdt,untyped}.rs (delegation-binding + retype
envelope read for context).

Limitations: static read-only; no kernel boot, no dynamic
validation. Generational/lock-ordering claims rest on the code's
own comments + the invariants named at each site. The healed-class
boundary is taken from AUDIT_FINDINGS.md at base -- a heal that
landed after this lane's base is outside the window.

## Honest negatives (verified clean, pinned green)

- Manifest TOCTOU: `consume_collection_and_spawn` validates,
  pin-verifies (SHA-256 over member bytes vs
  `PINNED_COMPONENT_HASHES`), then re-reads the SAME slice for
  dependency re-parse -- deterministic re-parse on identical
  bytes, no re-fetch of mutable input.
- Spawn failure atomicity (component path): preflight validates +
  pins ALL members before ANY spawn; per-member `unwind_spawn`
  frees in reverse acquisition order (unmapped stack frames ->
  destroy_vspace -> destroy_cspace_handle); collection rollback
  tears down prior boots.
- Thread delete at the door: generation-pinned binding, dying
  mark, IPC purge, provisioned-stack release keyed to the erased
  occupant's (vspace_root, generation) (sched/scheduler.rs:4866+
  + post-erase release arm).
- `SYS_TCB_CONFIGURE` decoded-vspace path consults
  `vspace_registration_state` under the CAP_SPACE hold +
  `mark_vspace_bind_pending` covers consult-to-commit.
- Init initramfs window validated + bounded with partial-map
  rollback (F-LD-1 healed); ELF class gates all landed
  (F-LD-5); mint-door heals (F-CP-1..7) verified absent from
  spawn findings' repro.
- `SYS_TCB_CREATE` bind is inside the CAP_SPACE->THREADS nest;
  unbound-object check is under the same hold as the bind.
- Auto-provisioned stack VA band (0x7FFE_FFFF_0000 -
  idx*2*PAGE_SIZE, idx<256) is disjoint from the telemetry,
  inventory, component-stack, and init-stack windows; `map_page`
  refuses a collision.

## Recommended fix order

1. F-LS-1 (M) -- READ-only cspace-root override: the only finding
   that confers authority across domains; gate to GRANT.
2. F-LS-2 (m) -- mint the declared grant set (or narrow the
   bootstrap root to match declarations); single largest gap
   between declared and conferred policy.
3. F-LS-3 (n) -- check the init registration return; one-line
   parity with the component twin.
4. F-LS-4 (n) -- convert post-load expects to honest errors +
   unwind (or record the panic-as-commit convention).
5. F-LS-5 (n) -- persist the component table (or record the
   BootSet-discard contract).
6. F-LS-6 (n) -- retarget IPC-buffer binding resolution to the
   caller's root / record provenance.
7. F-LS-7 (n) -- document or gate the inherit-then-restrict order.

## Gates

`bash tools/check-abi-freeze.sh` PASS; r01a-host lane suite run
under `R01A_HOST_REPO_ROOT` + `RUST_MIN_STACK=16777216` -- green
pins green, `defect_*` pins red-by-design until a fix lane lands
(per the lane contract; verbatim tails ride the sidecar
`kernel/logs/solo-integration/audit-loader-spawn.cmd.txt`).
