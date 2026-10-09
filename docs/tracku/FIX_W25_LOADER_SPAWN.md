# FIX lane `fix-w25-loader-spawn` -- F-LS-1..7

Branch `fix/w25-loader-spawn`, cut at `wave1/integration` tip
`459d45f82` (integrator merge tip carrying the
audit-loader-spawn record lane, merged PR #776). Heals the
seven OPEN findings of `w25-audit-loader-spawn`
(`docs/tracku/AUDIT_LOADER_SPAWN.md`; ledger rows F-LS-1..7
in `docs/tracku/AUDIT_FINDINGS.md`, Fix cells now name this
lane; status cells stay OPEN -- the integrator flips them at
merge).

Scoped grant: `kernel/src/cap/space.rs` +
`kernel/src/component/{consumer,validator}.rs` +
`kernel/src/loader/{mod,inventory}.rs` + `kernel/src/main.rs`
+ `kernel/src/sched/scheduler.rs` +
`kernel/src/syscall/mod.rs` + the freeze-doc/ledger surfaces
`docs/ring0/ABI-FREEZE-1.0.md` +
`conformance/abi-freeze-1.0.manifest.txt` (the three door-arm
edits drift watched `body SYS_*` members, so the lane carries
a sec.13 record row + gated `--amend` regen) +
`docs/tracku/AUDIT_FINDINGS.md` (Fix cells). ZERO other
production bytes; zero audit-pin re-aims (the audit module's
`defect_ls*` asserts flip green on the heals; its
literal-anchor pin `defective_sites_verbatim_at_pin`, the
pinned lexical/census recounts and `dir_loc("kernel/src")`
go red by construction -- expected-red, integrator re-aims).
Evidence `kernel/logs/fix-w25-loader-spawn/`; sidecar
`kernel/logs/solo-integration/fix-w25-loader-spawn.cmd.txt`;
pin module
`kernel/tests/r01a-host/src/r_fix_w25_loader_spawn.rs`.

## F-LS-1 (M) -- SYS_TCB_CONFIGURE r8 override gated on READ only

**Defect.** The door resolved `frame.r8` as
`CNode + READ` and installed the resolved cap as the
thread's whole CSpace root: a READ-right CNode cap minted for
inspection authorized binding a thread INTO that foreign
root, conferring its complete cap set -- the GRANT
delegation gate `resolve_source_grantable` enforces on
CNODE_COPY/MINT was bypassed.

**Fix.** The arm keeps the `CNode + READ` resolve and adds
`cap.has_right(CapRights::GRANT)` on the success arm; a
cap without GRANT refuses with the `u64::MAX` discipline.
Installing a foreign root is delegation, so the same GRANT
gate the mint/copy doors enforce now covers the install.

## F-LS-2 (m) -- declared grant/runtime/isolation policy dead-on-arrival

**Defect.** `spawn_component` consumed `spec.identity` +
`spec.abi` only; the validated `spec.grants` /
`spec.runtime` / `spec.isolation` fields traveled on the
`ComponentEntry` and were silently discarded -- every
component armed under the ADR-0005 Minimal root
(self CNode + bootstrap Untyped) regardless of declarations.

**Fix.** Fail-closed per the finding's own disposition: a
declared-but-unimplementable profile refuses the spawn
rather than arming a component whose declared policy never
lands. The spawn leg implements exactly one initial-root
profile (Minimal); declared capability grants, declared
resource ceilings, and declared MMIO/IRQ bindings have no
delivery or enforcement surface in this pipeline (authority
beyond Minimal arrives only via the S6 broker, never the
manifest), so `spawn_component` now returns the new
`ManifestError::DeclaredPolicyUnimplementable`
(`cm-declared-policy-unimplementable`) when
`spec.grants` is non-empty, any `runtime.*_limit` is
specified, or `isolation` declares an MMIO/IRQ binding.
The enforceable field of the declared profile --
`spec.isolation.domain_id` -- is carried onto the
`BootedComponent` record (`isolation_domain`) so the
registry below can group/teardown by domain. The stale
"Phase-6 mint leg consumes" doc comments were re-aimed to
the gate.

## F-LS-3 (n) -- init spawn discarded register_vspace_record return

**Defect.** The init spawn called
`register_vspace_record(pml4_frame, cspace_root.object_handle(), 0)`
and discarded the return; a full registry or tombstone left
init's vspace `NeverRegistered` so every stored-root door
silently refused init's own maps -- while the component
twin checked + unwound on the same call.

**Fix.** `let Some(vspace_generation) =
register_vspace_record(...) else { ... }` -- the record is
now armed BEFORE the first user-half mapping (the CSpace
root mint moved up with it), so every later failure arm
tears down by incarnation; a refused registration releases
the minted CSpace and the PML4 frame directly and returns
`Err`. The minted generation flows to the destroy door
instead of a bare root.

## F-LS-4 (n) -- post-load `.expect` panics left a half-armed vspace

**Defect.** `spawn_user_process`'s post-load legs
`.expect`-panicked on mid-spawn exhaustion -- PML4/direct-map
arms, `elf::load_elf`, telemetry map, `inventory::publish`
alloc/map, `create_root_cspace`, `create_user_thread`, and
`map_user_stack`'s alloc/map pair -- stranding a half-armed
hand-built vspace; the component path's transaction-complete
`unwind_spawn` convention (F-LD-5) was never applied here.

**Fix.** The whole spawn is now a transaction:
`spawn_user_process` returns
`Result<InitThreadIndices, &'static str>`; every mid-spawn
failure arm calls `unwind_init_spawn(pml4_frame,
vspace_generation, &created[..], Some(cspace_root
.object_handle()))` -- the mirror of `unwind_spawn`:
delete the already-created threads first (their TCBs still
name the live record), destroy the SystemManager CSpace
root if minted, then `destroy_vspace` tears the hand-built
PML4 down by incarnation (its user-half walk 0..256
reclaims every stack/ELF/inventory table and non-owned
leaf; the telemetry frame is kernel-owned and skipped;
the shared kernel half is never touched). `map_user_stack`
and `inventory::publish` report `Err` and free their own
mid-leg frames; pre-registration failures release the
CSpace/PML4 directly. The sole caller in `main.rs` holds
the single documented `.expect` commit point.

## F-LS-5 (n) -- BootSet component table logged and dropped

**Defect.** `consume_collection_and_spawn` returned a
`BootSet` of booted-component records; `main` printed the
count and dropped it -- no persistent kernel-side component
registry anchored later lifecycle ops.

**Fix.** `BOOTED_COMPONENT_REGISTRY: spin::Mutex<
Option<BootSet>>` in `consumer.rs` +
`install_booted_components` (install-once; a second
install returns the set to the caller) + the
`booted_component_count` / `booted_component_by_name` /
`booted_component_by_thread` accessors. The boot arm now
installs the set and prints `booted =
set.components.len()` from the table it retained --
lifecycle ops anchor on the same handles instead of
re-deriving identity from the manifest.

## F-LS-6 (n) -- IPC-buffer/notification bindings resolved in the TARGET's root

**Defect.** `SYS_TCB_SET_IPC_BUFFER` and
`SYS_TCB_BIND_NOTIFICATION` resolved the cptr inside the
target thread's CSpace root: a TCB-WRITE holder on the
victim could install the kernel-write binding (or the
bound notification) naming ANY cap the victim owned --
frame-level write authority the TCB-WRITE contract never
grants.

**Fix.** Both arms resolve the cptr in the CALLER's root
(`caller_root.id`): the manager installs its own frame /
notification. `resolve_ipc_buffer_frame` now requires
`READ | WRITE | GRANT` on the resolved Frame cap (the
binding hands the frame's kernel-write window across a
domain boundary -- a delegation check, same gate family as
F-LS-1) and `resolve_bound_notification` requires
`READ | GRANT`. The `ensure_tcb_target_isolation` consult
on the target's root is unchanged -- the arms still need
the target root for the isolation gate, only the operand
resolution moved.

## F-LS-7 (n) -- SYS_TCB_CREATE inherits caller roots wholesale

**Disposition.** Documented-and-pinned per the finding's
own option (a fresh-root wire flag would reshape frozen
ABI row 19's operand map; the inherit semantics are already
the frozen contract's recorded shape). The pair is the
same-authority sibling primitive: the caller composes the
child's root pair and `SYS_TCB_CONFIGURE` is the mandatory
restrict step for an isolated child -- r8 installs a
different CSpace root (GRANT-gated post-F-LS-1) and r10 a
registered vspace -- before `SYS_TCB_START`. The callee
now names the pair `inherited_cspace` /
`inherited_vspace` and its doc comment records the
inherit-then-restrict order as intended, so the provenance
is explicit at the install site rather than implied by the
door. The pin asserts the contract text on the callee.

## Gates

- `cargo check -p veridian-kernel --target
  x86_64-unknown-none` (default + `--features
  pci-program`) -- clean (ambient warnings only).
- `bash tools/check-abi-freeze.sh` -- PASS under the
  sec.13 record row + gated `--amend` regen (three
  `body SYS_*` members named).
- Own pin: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=
  /tmp/cargo-fix-ls cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib
  r_fix_w25_loader_spawn`.
- `rustfmt --edition 2021` on the authored pin file;
  US-ASCII on all authored files.
- Expected-red on merge: the audit module's
  `defective_sites_verbatim_at_pin` + lexical/census
  recounts (`lexical_spine_recount`,
  `dir_loc("kernel/src")`) -- the integrator re-aims them
  as part of the merge; `defect_ls*` flip green.
