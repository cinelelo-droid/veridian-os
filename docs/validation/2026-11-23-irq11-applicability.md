# SEC-01 / F-IRQ-11 — Solo applicability disposition

Date: 2026-11-23. Branch: `agent/cycle2-irq11`.
Base SHA: `eaf2de5c4090e3a2f6530abcdc85f242dc9c3e8a`.
Worktree: `C:/Users/leo1l/Haze/repos/cinelelo-droid/veridian-os-cycle2-irq11-2026-11-23`.

## Disposition

**Not applicable to this Solo-derived branch; no production or test port.**
The vulnerable Wave 1 path — evict a binding, return its line to a caller, then
mask that line after releasing the registry — does not exist here. This branch
has no IRQ reaper, dead-notification drain, claim-unbind sweep, or registry
removal/rebind path. Its sole runtime `ioapic::mask` call is ISR mask-on-arrival,
which the original finding explicitly excludes from F-IRQ-11.

Only this validation document is added. No IRQ/IOAPIC/binding production file,
host test, registration, ABI, `AGENTS.md`, or unrelated subsystem is changed.
The Wave 1 finding is **not closed** by this disposition: its production fix and
focused host evidence remain subject to the full Wave suite and native/SMP
validation recorded as missing on the fix branch.

## Finding and Wave 1 production correction

The finding was minted records-only by `fce09d9c697c2958106fd8ba2e8ec8499e08e478`;
that commit made no production edits. At Wave base
`c1c46da607a1bdfb5a3d015860be15412c201089`,
`docs/tracku/AUDIT_INTX_LATEMASK.md:20-38` defines the harmful order:

1. reap evicts binding A from line L;
2. a new binding B is installed on L and ACK unmasks it;
3. the old caller's delayed `ioapic::mask(L)` lands on B.

The same record classifies ISR mask-on-arrival as out of this finding
(`docs/tracku/AUDIT_INTX_LATEMASK.md:67-79`, especially line 69).

The pre-fix Wave implementation shows the window directly:

- `kernel/src/syscall/abi.rs:1506-1573`: `reap_dead_bound_interrupts` removes
  entries under IRQ-atomic registry holds, then returns the freed line numbers.
- `kernel/src/syscall/abi.rs:1584-1595`: `irq_line_still_bound` checks the
  registry, releases it, and returns a boolean.
- `kernel/src/syscall/mod.rs:3995-4005`, `5026-5036`, `8548-8559`, and
  `8961-8972`: four post-reap callers check that boolean and mask later.
- `kernel/src/syscall/abi.rs:1403-1414`: the dead-notification drain has the
  fifth late mask after its eviction sweep.

The real production correction is
`054b9efb1a7ad11ae1b0ce3949c109e69a673c40`, whose parent is the Wave base above.
It adds `kernel/src/syscall/irq_mask.rs:8-21`: the unbound decision and mask
callback execute while the same `spin::Mutex` guard remains held. The bare-metal
wrapper at fixed-branch `kernel/src/syscall/abi.rs:1579-1592` excludes local
interrupts, rejects out-of-range/MSI numbers, and takes no CAP/CDT lock. The four
callers become `kernel/src/syscall/mod.rs:4002`, `5029`, `8548`, and `8957`; the
drain becomes `kernel/src/syscall/abi.rs:1413`. Thus a rebind either precedes the
consult and suppresses the mask, or follows the completed mask. No generation or
new rebind mechanism was needed.

The correction also includes focused production-code host coverage in
`kernel/tests/irq11-host/src/lib.rs:21-175`: registry exclusion during the effect,
rebound incarnation, surviving shared binding, unrelated line, backend error,
a two-thread rebind/ACK overtaking attempt, and a five-callsite structural pin.
The optional native diagnostic is separate (`kernel/src/syscall/abi.rs:1594-1625`
and `kernel/src/arch/x86_64/ioapic.rs:226-253` on the fixed ref); it is not the
served serialization mechanism.

Inspected ref tip: `origin/fix/sec01-irq11-mask-serialization` =
`2fba6764c33db2e3b0ae11eac270cb1b7272465c`. Later commits are not additional
production heals:

- `5c1009e2db6caaba0c1558818ff04a6da6b19c11`: ABI/freeze documentation only.
- `ae99cfb072e0262947b9cb9edd9bcf3b1a45c6e1`: one-line test-diagnostic call
  through the syscall re-export, under `sec01-irq11-selftest`; it does not alter
  the serialization logic.
- `2fba6764c33db2e3b0ae11eac270cb1b7272465c`: host mirror
  `create_kernel_thread` changed from `usize` to `Option<usize>`, its one mirror
  caller updated, and the interrupted-validation record added. It touches no
  `kernel/src` production file.

Repository records identify PR #909 as this Wave-targeting branch
(`docs/branches/triage-2026-11-18-open-prs.md:81`) and distinguish its retained
production correction from the blocked full suite
(`docs/branches/status-2026-11-18-session2.md:13,57-63`). Live PR metadata was not
independently retrieved: `gh` is unavailable and the unauthenticated GitHub API
returned 404. The comparison therefore uses the local remote-tracking ref and
these committed records, not an assumed current PR head.

## Current Solo evidence

The current registry is a different, smaller mechanism:

- `kernel/src/syscall/abi.rs:113-119`: `BoundInterrupt` stores only `irq: u8`,
  `notification_id`, and `badge`; `BOUND_INTERRUPTS` has 16 optional slots.
- `kernel/src/syscall/mod.rs:2726-2800`: BIND looks up Interrupt and Notification
  capabilities, rejects a duplicate line, inserts under the registry lock, and
  programs the IOAPIC entry masked (`2757-2785`). There is no pre-bind reap.
- `kernel/src/syscall/mod.rs:3851-3873`: ACK looks up an Interrupt capability and
  unmasks its encoded line. This is not the Wave generation/claim/handler-gated
  ACK path and is not claimed equivalent.
- `kernel/src/syscall/mod.rs:5164-5208`: interrupt delivery reads the first
  matching binding and signals its notification; it does not evict or rebind.
- `kernel/src/arch/x86_64/idt.rs:167-177`: hardware IRQ arrival masks the physical
  line, dispatches it, then sends EOI. This is not a delayed effect retained from
  an earlier binding incarnation.
- `kernel/src/arch/x86_64/ioapic.rs:42-79`: configure/mask/unmask are direct RTE
  operations; no reap, binding identity, or generation is involved.

A source-wide census of `kernel/src` found no occurrence of
`reap_dead_bound_interrupts`, `drain_pending_irq_deliveries`,
`irq_line_still_bound`, `mask_unbound_irq_line`, or
`unbind_irq_lines_for_claim`. `BOUND_INTERRUPTS` occurs only at
`kernel/src/syscall/abi.rs:119` and `kernel/src/syscall/mod.rs:2757,2796,5166`.
There is no slot clearing/take or other registry-removal assignment in the
syscall sources. Consequently there is no freed line that can be reassociated
before an old caller masks it.

The complete IOAPIC effect-caller census outside the driver is:

| Current site | Effect | Classification |
|---|---|---|
| `kernel/src/arch/x86_64/idt.rs:171` | mask on IRQ arrival | ISR-side; outside F-IRQ-11 |
| `kernel/src/arch/x86_64/mod.rs:228,230` | boot-time keyboard/UART routing | initialization |
| `kernel/src/syscall/mod.rs:2785` | configure new binding masked | BIND, under registry lock |
| `kernel/src/syscall/mod.rs:3871` | ACK unmask | no preceding Solo reap/rebind |

The broker path is separate from this legacy binding registry and performs no
IOAPIC mask: `kernel/src/platform/broker/broker.rs:208-242` validates lifecycle,
single delivery, and manifest-declared source before issuing a generation-bound
grant; `kernel/src/platform/broker/session.rs:81-89` rejects a mismatched or
second grant. No broker code is changed, so INV-SYM's common capability-mediated
delivery surface and existing fail-closed checks remain untouched.

## Why no port

Porting `mask_if_unbound` without the Wave reaper/drain would add an unused
abstraction and tests for a state transition this branch cannot perform. Porting
the Wave registry, ACK gates, MSI/control doors, or lifecycle machinery solely to
make the fix applicable would be a new feature/security redesign, not the smallest
correction for F-IRQ-11. The earlier scope review reached the same baseline
distinction (`origin/docs/sec01-irq11-applicability`,
`docs/baselines/SEC-01-IRQ11-SCOPE.md:18-29,101-122`); this record revalidates it
at the newer Solo SHA rather than copying that historical result.

Reopen applicability if a future integration imports any Wave IRQ lifecycle
helper, registry eviction, claim-unbind, dead-notification drain, or line
reassignment. At that point the production delta to evaluate is `054b9efb1`'s
serialization helper plus all five callsites and its focused host tests — not
the later harness signature repair or optional diagnostic commits.

## Checks and limitations

Static commands run from the stated worktree:

```sh
git grep -n -E 'reap_dead_bound_interrupts|drain_pending_irq_deliveries|irq_line_still_bound|mask_unbound_irq_line|unbind_irq_lines_for_claim' HEAD -- kernel/src
# no matches; git grep exit 1

git grep -n 'BOUND_INTERRUPTS' HEAD -- kernel/src
# exactly the four references listed above

git grep -n -E 'ioapic::(mask|unmask|configure_irq)' HEAD -- kernel/src ':!kernel/src/arch/x86_64/ioapic.rs'
# exactly the five caller lines tabulated above

git show --stat --oneline 054b9efb1 ae99cfb07 2fba6764c
# production correction, diagnostic wiring, and harness-only follow-up separated
```

`git diff --check` exits 0 with no diagnostics (there is no tracked diff).
Because the new document is untracked,
`git diff --no-index --check /dev/null docs/validation/2026-11-23-irq11-applicability.md`
also emits no whitespace diagnostics; its exit 1 is the expected
"files differ" status for `--no-index`, not a whitespace error. Focused/full host
tests and `cargo check` were not run because no code changed; the task requires
those gates for code changes. Historical Wave 7/7 focused results were inspected,
not rerun or attributed to this Solo SHA.

This is a source-applicability disposition, not proof of global IRQ safety,
ACK authority, interrupt loss behavior, SMP correctness, or hardware operation.
No QEMU/TCG, KVM, multi-AP, or physical IOAPIC campaign was performed. In
particular, Solo's simpler ACK path and direct IOAPIC access remain outside this
finding's certification. Wave 1's full r01a suite and native rebind/ACK readback
remain open as recorded on the fix branch.
