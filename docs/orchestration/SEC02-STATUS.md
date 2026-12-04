# SEC-02 — corrected status (2026-12-04)

Written after Lane 8 re-read the runtime log and after the architect's own
boot of the integrated tree reproduced the same line. This supersedes the
earlier "SEC-02 verified at runtime" claim. It does **not** say the fix was
wrong; it says what it actually proves.

## What is proven

An unowned Ring-3 caller can no longer obtain an IoMem capability by retyping
an undeclared window. Observed on `alpha/integration` (TCG):

- `[init] ERROR: unowned declared-window retype minted a cap!` — **0
  occurrences** (baseline `n2-vfs/.../serial-l2.log:25553`).
- `[init] Phase 7 Part 4 successful!` — present (absent at baseline).
- The boot still reaches the native shell (`veridian> `), 5 prompts in Lane 8's
  capture and the shell session is unaffected.
- Independent reproduction of the mechanism change by the architect's own gate
  boot on the integrated tree, line 1393:
  `[CAP] No eligible Reserved/MMIO region for slot 20 (kernel-owned/fb/reserved overlap or none mapped)`

## What is NOT proven

The refusal does **not** come from the §1.3 declared-window ownership gate.
With `d4519f39e` the carve produces nothing when the declared base is not an
eligible region, so:

- slot 20 holds no source capability at all;
- both slot-20 legs (`MMIO to Frame`, `declared-device`) stop at CPtr
  resolution with `[SYSCALL] SYS_RETYPE: invalid capability pointer`;
- the ownership arm inside `retype_into_slot` **never executes**.

The two "✓ … rejected correctly" lines for those legs are therefore vacuous,
and the phase-complete line is not evidence of the gate working.

## Functional cost introduced by the current fix

`[CAP] Created MMIO/Reserved Untyped at slot 20 for phys 0x800000` (baseline,
`serial-l2.log:1400`) no longer happens: the SystemManager loses its MMIO
untyped. The demonstrated native path still boots and runs, so this is not a
boot blocker, but it is a capability the system used to have.

## What would close it

Lane 7's `c51db6b4e` shape (single predicate; carve stays at the baseline
`0x800_0000`; the declaration anchor moves so the gate always covers the
retypeable window; the gate consumes the published window and refuses on
overlap). It is **not** an ancestor of the integration tip.

Required observation for closure — the refusal must be attributable:

| serial line at the declared-window leg | meaning |
|---|---|
| `[init] ✓ declared-device retype refused without ownership` preceded by the ownership refusal text | gate is the mechanism — closed |
| preceded by `[SYSCALL] SYS_RETYPE: invalid capability pointer` | still no source cap — not closed |
| a mint | fix rejected |

## Related finding (registry)

`[REG] reply-failure tolerated: FAIL` is **not** a lost reply. In the failing
boot the registry serves both lookups (`probe=1`, `post=1`); the only failing
conjunct is `timed_out=0` with `spins` at the 2 000 001 cap and no
`[reg-doomed]` line. Candidate causes remain the yield budget elapsing before
the client deadline, or the reply-wait deadline not lapsing on that path;
`IPC_TIMEOUT_FIRED`/`_LAPSED` appear in no recorded boot, passing or failing,
so the wire cannot arbitrate. Closing it needs one instrumented boot.
