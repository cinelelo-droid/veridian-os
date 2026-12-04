# SEC-02 — CLOSED at runtime (2026-12-04)

Supersedes the earlier "mint prevented, mechanism unproven" note. The gate is
the refusing mechanism, observed on an immutable snapshot of the integration
tip, and the classification is positive on every criterion worth checking.

## The observation (TCG, QEMU 10.2, `-smp 1`, 256 MiB)

Lane 8 booted a pinned `git archive` snapshot of `33988f921` with the CI gate
(`-KernelFeatures r02b-i1-logical-topology,pci-program,iommu-program-confirm,uart-claim-mirror`,
`-InitFeatures blk-conf-profile`). Serial: `kernel/logs/sec02/serial-l8-sec02-gate.txt`.

```
1399 [CAP] SEC-02: declared reserved page 0x9f000 is not an eligible Reserved/MMIO
     region -- re-anchoring the carve to the eligible page
1400 [CAP] refusal-gate F-L7-SEC02-1 armed window=0x800000 len=0x8000
1401 [CAP] Created MMIO/Reserved Untyped at slot 20 for phys 0x800000
2169 [SYSCALL] SYS_RETYPE: Usable RAM cannot be retyped to IoMem
2170 [init] ✓ Usable RAM to IoMem rejected correctly
2171 [SYSCALL] SYS_RETYPE: Non-RAM/Reserved memory can only be retyped to IoMem
2172 [init] ✓ MMIO to Frame rejected correctly
2173 [SYSCALL] SYS_RETYPE: refusal-gate F-L7-SEC02-1: unowned IoMem retype over
     a declared device window refused
2174 [init] ✓ declared-device retype refused without ownership
2175 [init] Phase 7 Part 4 successful!
veridian> prompts: 5
```

## Why this counts

- The window **exists** (1401) — the previous vacuous state (`No eligible
  Reserved/MMIO region for slot 20`) is gone, so the functional cost that the
  earlier fix introduced is also gone.
- The refusal is **the gate's own signature** (2173), not `invalid capability
  pointer`: the ownership arm executed and refused.
- No `minted a cap` line anywhere, and both neighbour legs still refuse, so the
  fix did not merely shift the failure.
- A refuse-everything fix is excluded by the host positive control
  (`declared_window_iomem_retype_gates_on_ownership_with_positive_control`:
  claim → the same retype mints `CapType::IoMem`).

## Harness defects that had to be cleared first (worth remembering)

The verification was blocked three times by the measuring apparatus, not by the
kernel: the gate built from the caller's CWD while staging from `-ProjectRoot`
(so a pre-fix kernel was booted), a moving worktree changed under the build, and
a nested snapshot merged two `.cargo/config.toml` files producing duplicate
`build-std` and overlapping sections at `0x200000`. Boot a pinned snapshot and
assert a token count in the booted image before believing any marker.

## Still open on this path (not SEC-02)

- The gate's own spec is contradictory: the required S10 marker is literally
  `[REG] reply-failure tolerated: FAIL` while `FAIL` is a forbidden token, and
  `[loader] memory grant provisioning failed; spawn denied` is forbidden yet
  printed by every image that reaches the prompt. Routed to the gate owner.
- Lane 7's finding: the slot-21 carve hands Ring 3 the whole framebuffer
  (`floor_log2(fb.size)`) while only the first 4 KiB is declared, and the console
  payload retypes it for 1000 pages. Now impossible to inherit silently — every
  carve must publish an explicit policy, and this one publishes
  `GatePolicy::Exempt("console display path")`. Narrowing it is a P1 follow-up
  that needs console/claim coordination.
