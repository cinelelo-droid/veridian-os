# SEC-01 / F-GC-2 — live IoPort revocation integration

Date: 2026-11-23. Branch: `agent/ioport-live-revoke`.
Base SHA: `8cbf93b780a727636dc5e2c29fdc61c4bae1ca94`.
Source correction: `168011c8825a11b00f6c955c84933fbef956cb2a` on
`hoplite/lepreon-d295756e--boot-ownership--io-revoke`.
Historical evidence inspected but **not applied or reused as a new result**:
`bb59a2d508c838f272bb86284ef863597467aec0`.

Status: production/test delta integrated and host/build gates passed; live SMP
revocation remains unproven. Changes are intentionally uncommitted.

## Integrated change

The six code/test paths from `168011c88` were first applied to the stated base:
`kernel/src/arch/x86_64/smp.rs`, `kernel/src/arch/x86_64/tss.rs`,
`kernel/src/sched/scheduler.rs`, `kernel/src/syscall/mod.rs`,
`kernel/tests/r01a-host/src/ioport_revoke_tests.rs`, and
`kernel/tests/r01a-host/src/lib.rs`. The historical documentation, serial logs,
AGENTS.md changes, and evidence files from `bb59a2d50` were not copied.

Architect review then closed the remaining `SYS_CNODE_MOVE` removal path:
`CapabilitySpace::move_cap_between_slots` now reports whether the moved object
was an IoPort, and the syscall wrapper performs the same guarded recompute and
live IOPB synchronization as revoke. A host regression verifies that moving an
IoPort out of the root CNode removes its range from the root authority.

The host bitmap suite was extended from two to five production-TSS tests. The
new cases cover inverted ranges, the `(0, 0)` empty-slot sentinel (including
fail-closed denial of port zero), overlapping/repeated rebuilds, removal of
stale bits, the full `0..=0xFFFF` range without overflow, and preservation of
the IOPB end sentinel.

## Review findings

- **Ordering and authority:** enable/revoke mutations use a fail-fast
  `try_lock` guard. Revoke removes the CDT subtree and invalidated capabilities
  under `CAP_SPACE`, then recomputes ranges in separate THREADS, CAP_SPACE, and
  THREADS phases. The write phase revalidates TCB generation, root object ID,
  root type, and root CDT node; a changed/dying authority receives no ranges.
  No syscall ABI or `SyscallFrame` signature changed. IoPort lookup still uses
  the caller's current CSpace and requires READ; target TCB WRITE and existing
  cross-root control checks remain in force. No native/driver-domain bypass was
  introduced, preserving INV-SYM's capability-mediated hardware boundary.
- **Per-CPU ownership:** the TSS/IOPB remains per CPU. Only the local CPU
  writes its `CORE_TSS`; remote CPUs are requested to rebuild their own bitmap.
  The TSS layout, `iomap_base`, and deny-all sentinel are unchanged. Context
  switch and live refresh now share the same reset-then-apply helper.
- **Scheduler/preemption:** vector 250 reaches `yield_now`, which services the
  refresh before making any scheduling decision. A refresh does not force a
  context switch: the current thread may keep running with its new bitmap. The
  local path disables interrupts while reading the current queue/TCB and
  rebuilding the TSS. Remote request publication uses AcqRel, the target reads
  with Acquire, and ACK uses Release after the local rebuild; the revoker waits
  with Acquire. Thus success is not reported before the target publishes its
  completed local write.
- **Error paths:** invalid ranges are ignored by the bitmap builder; invalid
  CPU/topology targets, busy ICR, and ACK timeout return errors. ICR and ACK
  waits are iteration-bounded, not real-time bounds. The syscall path panics
  rather than returning success when synchronization fails. This stops the
  revoking CPU; it is **not proof of a global fail-stop**. An unrefreshed remote
  TSS can retain hardware permission until a later successful IPI even though
  the capability and cached authority have already been removed.

## Remaining limitations / review items

1. Host tests exercise the production bitmap transformation, not IPI delivery,
   cache coherence on silicon, scheduler interleavings, or Ring 3 `in`/`out`.
   The bringup self-test was compile-checked, not executed in this campaign.
2. No QEMU/TCG, KVM, multi-AP boot, or physical-hardware run was performed.
   Historical logs in `bb59a2d50` are not evidence for this base or these
   changes. In particular, no new SMP proof is claimed.
3. Explicit revoke and move-based removal from the root CNode now both
   recompute cached ranges and synchronize active IOPBs. The pre-existing
   four-range representation still deliberately denies additional ranges.
4. The existing four-range TCB representation and first-four-cap derivation
   are unchanged. Additional ranges can be omitted (denied, not amplified), and
   the `(0, 0)` sentinel cannot represent a singleton port-zero grant.
5. Remote ACK/ICR failure injection, migration/TCB reuse during the sweep, and
   a remote active holder still require live SMP validation.

## Commands and results

Environment: Windows 10.0.26300 x64, Git Bash, MSVC toolchain;
`rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`,
`cargo 1.100.0-nightly (e8cb6245 2026-08-22)`.

The repository-root `.cargo/config.toml` enables freestanding `build-std`.
Consequently the canonical host harness was invoked from `C:/Users/leo1l`,
outside that configuration hierarchy, with an absolute manifest path. No Cargo
configuration or lockfile was changed.

### Source application

From the worktree root:

```sh
git diff 168011c88^ 168011c88 -- \
  kernel/src/arch/x86_64/smp.rs \
  kernel/src/arch/x86_64/tss.rs \
  kernel/src/sched/scheduler.rs \
  kernel/src/syscall/mod.rs \
  kernel/tests/r01a-host/src/ioport_revoke_tests.rs \
  kernel/tests/r01a-host/src/lib.rs | git apply --check -
# repeated without --check -, followed by git apply -
```

Result: clean check and application; no conflicts.

### Focused IOPORT host tests

The literal required command was first run from the worktree root:

```sh
cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --locked ioport
```

Result: exit 101 before tests, with duplicate core lang item `sized`, because
the host test inherited the repository's freestanding `build-std` configuration.
This is an invocation/configuration failure, not an IOPORT test failure.

Successful invocation from `C:/Users/leo1l`:

```sh
RUST_MIN_STACK=16777216 cargo test \
  --manifest-path C:/Users/leo1l/Haze/repos/cinelelo-droid/veridian-os-agent-ioport-2026-11-23/kernel/tests/r01a-host/Cargo.toml \
  --locked ioport
```

Result: **7 passed, 0 failed, 0 ignored, 965 filtered out**. This includes five
`ioport_revoke_tests` and the two existing IoPort mint tests.

### Architect follow-up: CNODE_MOVE regression

From `C:/Users/leo1l`:

```sh
RUST_MIN_STACK=16777216 cargo test \
  --manifest-path C:/Users/leo1l/Haze/repos/cinelelo-droid/veridian-os-agent-ioport-2026-11-23/kernel/tests/r01a-host/Cargo.toml \
  --locked cspace_move_reports_ioport_authority_removed_from_root
```

Result: **1 passed, 0 failed, 972 filtered out**. The test verifies that the
root range disappears when an IoPort moves into a child CNode and that the move
reports IoPort authority removal to the syscall wrapper.

### Full canonical host harness

From `C:/Users/leo1l`:

```sh
RUST_MIN_STACK=16777216 CARGO_BUILD_JOBS=2 cargo test \
  --manifest-path C:/Users/leo1l/Haze/repos/cinelelo-droid/veridian-os-agent-ioport-2026-11-23/kernel/tests/r01a-host/Cargo.toml \
  --locked --no-fail-fast -- --test-threads=1
```

Result: library **954 passed, 0 failed, 19 ignored** (973 discovered); one
integration test ignored; doctests **19 passed, 0 failed, 0 ignored**. Existing
unexpected-cfg/unused/dead-code warnings remain.

### Freestanding kernel checks

From the worktree root:

```sh
cargo check -p veridian-kernel --target x86_64-unknown-none --locked
cargo check -p veridian-kernel --target x86_64-unknown-none --locked \
  --features bringup-self-tests
cargo check -p veridian-kernel --target x86_64-unknown-none --locked \
  --features bringup-self-tests,r02b-i1-logical-topology
```

Results, respectively: **Finished dev** in 23.75s, 8.10s, and 5.06s; zero errors.
After the architect follow-up, the default check and the combined
`bringup-self-tests,r02b-i1-logical-topology` check were re-run successfully
with zero errors. The default, self-test, and logical-topology IPI mapping
configurations all compile. Existing warnings remain (422, 394, and 321 kernel
warnings in the original runs). `git diff --check` also passed.

Root `cargo test --workspace` was not used as a gate: the task identifies its
duplicate core lang-item failure as pre-existing on this Windows setup.
