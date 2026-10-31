# Lane 12 — SYS_PRINT input-bounds audit (fail-closed style)

Scope: the `SYS_PRINT` / `SYS_DEBUG_*` family. Finding: **no `SYS_DEBUG_*`
syscall exists** in `shared/src/syscall_abi.rs` — `SYS_PRINT` (nr 4) is the
sole member of the debug-print family (`VCPU_RUN_EXIT_DEBUG` is an unrelated
VM-exit reason). Audit therefore covers SYS_PRINT only.

## Handler — `kernel/src/syscall/mod.rs:1761-1807`

```
RDI = str_ptr, RSI = str_len  →  0 / MAX
```

Input bound checks, in order:

1. `len = frame.rsi as usize` — lossless on x86_64 (u64 → u64).
2. `len > 4096` → `[SYSCALL] SYS_PRINT: invalid user pointer/length` +
   `u64::MAX`. Hard cap: a malicious/buggy task can never stream more than
   4 KiB per call or spin the kernel longer. FAIL-CLOSED.
3. `len == 0` → `0`. No pointer touch.
4. Copies in ≤256-byte chunks via `mm::usercopy::copy_from_user`, which is
   double fail-closed:
   - `validate_user_window` (`usercopy.rs:200`): `validate_user_bounds`
     (`user_range.rs:13`) rejects non-canonical/overflowing ranges
     (`checked_add` end, `USER_CANONICAL_TOP` bound), then translates EVERY
     page of `[ptr, ptr+len)` in the active PML4 — any hole → `Unmapped`.
   - The `rep movsb` is wrapped in the armed per-CPU recovery window
     (`gs:[16]` recovery RIP, `gs:[96..104]` region bounds) so a page unmapped
     between validation and copy faults into `Unmapped`, not #PF in kernel.
   - Any error → serial log + `u64::MAX`. FAIL-CLOSED.
5. `current_ptr += chunk_len` — cannot escape validation: each chunk is
   range-checked before copy, and a wrapped pointer lands on an
   unmapped/canonical-violating address → `MAX`.
6. Non-UTF8 chunk → per-byte `as char` print; no panic path.

Residual (accepted, pre-existing): chunks already printed are not rolled
back if a later chunk fails — a ≤4 KiB partial line on serial. Side effect
is console output only; no state corruption. Matches the codebase's
debug-print contract (`0 / MAX`).

## Verdict

PASS — SYS_PRINT already enforces `len ≤ 4096`, per-chunk canonical-range +
mapped-window validation, and fault-armed copy. No change required; nothing
to harden further without changing the ABI. The adjacent
`SYS_TCB_FAULT_GET_SNAPSHOT` (`out_ptr`) uses the same `copy_to_user`
window validation — consistent fail-closed style.
