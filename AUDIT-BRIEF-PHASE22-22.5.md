# Engagement Brief — Phase 22.5 External Re-Review (Corrective Cycle C1)

**Reviewer:** GLM-5.3 (external, read-only)
**Repository:** `veridian-os`, branch `hoplite/parion-f1e092d0`
**Pinned HEAD:** `722b46f12deccffe31a195242a6753cd0681358d`
**Prior audit:** `AUDIT-EXTERNAL-PHASE22-2026-09-16.md` (verdict HOLD)
**Corrective plan:** `PLAN-PHASE22.md` rows 22.4a–e + ledger
**Commissioned by:** architect, per `PLAN-PHASE22.md` step 22.5
**Date:** 2026-09-16

---

## Mission

Re-review the 22.4a–e corrective cycle: verify every finding from the
22.3 audit is closed or correctly dispositioned **at the pinned HEAD**,
hunt for regressions the cycle introduced, and issue the Track-E gate
verdict. Do not re-audit the whole surface — verify the delta
`37f6fc56..722b46f1` plus the specific claims below. Nothing is taken
on faith: re-derive each claim from source.

## Accepted range under review

```
6966dd1f  22.4a  F-22-11 FMASK 0x47700 + cld ×2
f85d8b77  22.4b  F-22-12 verification-first, invariant codified
ee5e56e2  22.4c  F-22-13 MAP_ANON bound + zeroing + rollback
8dbbbe0d  22.4d  hardening batch (F-22-15/16, F-22-4, F-22-10)
722b46f1  22.4e  dispositions (F-22-2 removal, F-22-14 note, F-22-1/9 deferrals, F-22-8 close)
```

## Per-finding verification tasks

1. **F-22-11 (CRITICAL → must be closed).** `syscall.rs`: FMASK
   literal is `0x47700` = IF|TF|DF|IOPL|NT|AC (the audit's `0x6400`
   was arithmetic-wrong — confirm `0x47700` covers DF=bit10, TF=bit8,
   NT=bit14). `cld` is first instruction of `syscall_entry` AND present
   in `isr_common_stub` after the conditional-swapgs `1:` label (the
   IDT door — hardware does not clear DF on exception delivery; the
   original audit scoped only the syscall door). Confirm no other
   user-reachable entry path bypasses both fixes (fastpath entry,
   resume trampolines). Confirm the r22_4 pin tests assert FMASK bits
   + both `cld` sites.
   **Known evidence limitation to assess, not refute:** under QEMU-TCG,
   `helper_syscall` clears DF regardless of FMASK (empirically verified
   by the implementer), so pre-fix corruption is not demonstrable under
   emulation. Judge whether the evidence chain (pin tests + SDM
   semantics + TCG negative-control run) is honestly classified —
   the fix is required for real hardware regardless.
2. **F-22-12 (MEDIUM → verified-residual).** Independently re-verify:
   (a) IF=0 at both `swapgs`→`sysretq` sites — trace every `sti`/
   `without_interrupts` path to exit; (b) no post-entry write site
   exists for the staged user RIP/RFLAGS/RSP (exhaustive grep) and
   `FAULT_REPLY` patch is validator-filtered, so `sysretq` cannot
   `#GP` in-window. If either fails, the residual-accept ruling falls
   and this is an open defect. If both hold, judge whether the codified
   invariant (no `gs:` access in window-reachable handlers) is
   enforceable as documented.
3. **F-22-13 (MEDIUM → must be closed).** `SYS_VSPACE_MAP_ANON`
   (feature-gated): `checked_add` bound vs `USER_CANONICAL_TOP`;
   per-frame zeroing before map; rollback unmaps+frees every committed
   page on partial failure. Check the rollback for a missed-wedge path
   (unmap failure handling) and that `num_pages` can't itself overflow
   the loop bound inconsistently with the checked range.
4. **F-22-14/15/16 (LOW → dispositioned/fixed).** Contract honesty note
   for WRITE-implies-READ is accurate; dispatch range checks added
   (action ∉{0,1,2,3} → MAX; `target_cpu` via `placement::valid_cpu`);
   check the new consts (RESTART/RESUME) are twin-parity consistent.
5. **F-22-2 (pre-filed → removed).** `ipc_receive_window` field, both
   stores, and validation are gone; woken-peer R13 now stores 0;
   contract marks RECV RDX / REPLY_RECV R8 / CALL R13 "reserved —
   ignored (pass 0)". Grep for dangling consumers in kernel AND
   userland (init/roottask/vfs_server/provider_svc raw-asm sites —
   did any rely on the stored window or the R13 echo?).
6. **F-22-4/9/10 (INFO → dispositioned).** vmm_smoke shift dropped;
   r12–r15 zeroed in `syscall()`/`syscall7()`; `preserves_flags`
   removed — confirm no caller depended on preserved flags.
7. **F-22-1/8 (pre-filed → deferred/closed).** Deferral text in §9 is
   honest; F-22-8 close is consistent with contract §3.6.13.

## Regression hunt (the point of re-review)

- `cld` placement: is any instruction between entry and `cld`
  DF-sensitive? Is `cld` reachable on EVERY path through both stubs
  (including the no-swapgs kernel branch)?
- FMASK `0x47700`: does masking AC/IOPL/NT break any kernel path that
  legitimately needs them? (Kernel should run AC=0, IOPL=0, NT=0 —
  confirm nothing sets them.)
- MAP_ANON rollback: does `unmap` on a partially-mapped range double-
  free or leak the PT structures? Is the direct-map zeroing done
  before the page is user-visible?
- Receive-window removal: ABI surface change — confirm the contract
  calls it reserved-ignored rather than reusing the registers, and
  that `abi_gates` still passes (no name removed that the pin
  expects).
- Any new code path where an early `return` skips a lock release or
  leaves a TCB/endpoint in a half-mutated state.

## Environment

Same as 22.3: `cargo test -p r01a-host` fails on this Windows host
(E0152 build-std leak — environmental, NOT a finding). `cargo check`
is clean at HEAD for kernel (default + `vspace-map-anon`), shared,
libveridian, vmm_smoke, init (default + `r22-df-gate`). Pin tests and
twin-parity may be verified by source-text equivalence.

## Output

Create **only** `REVIEW-EXTERNAL-PHASE22-C1-2026-09-16.md` at repo
root, matching `REVIEW-EXTERNAL-PHASE21-C1-2026-09-14.md` format:
verdict header (reviewer, repo, branch, reviewed HEAD, prior audit),
per-finding closure table (ID → verified-closed / still-open /
disposition-accepted, with re-derived evidence), regression section,
and the **Track-E gate verdict**: CONFORMANT (gate closes) or
HOLD — second corrective cycle. Read-only attestation footer.
