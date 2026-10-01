# W14-VMM-STACK — per-spec domain stack sizing: the vmm's halt-census overflow closed (stack 4→16 pages)

Status: **BOUNDED-ADVANCED** on `impl/w14-vmm-stack` (base
`origin/wave1/integration` @`1f2194da0`). Closes the named run-tail
bound of the w13-guest-oom carrier: the guest completes kernel init
(`Freeing unused kernel image (initmem) memory: 2636K`), the leg's
halt waypoint fires, and the `w9_halt_census` call faults on a
stack-proximate user write — the leg parks thread 7 as Faulted and
the runner's terminal marker never emits.

## 1. The defect (committed evidence, verbatim)

`kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.log`:

```
[guest] [  867.456102] Freeing unused kernel image (initmem) memory: 2636K
[HYP] VM-exit reason=0xc qual=0x0 rip=0xffffffff819d2a1e -> stop
[vmm_smoke] w4 guest halt after exits=31760
[#PF-EMERG] cr2=0x00007ffffffeb430 rip=0x0000000000410092 rsp=0x00007ffffffeb408 err=0x0000000000000006
[USERFAULT] ring-3 fault, no fault_handler — parking thread 7 as Faulted (vector=14 rip=0x410092)
```

The fault is a user WRITE (err=6) at `cr2=0x7FFF_FFFE_B430` —
`0x7FFF_FFFF_0000 - 0x7FFF_FFFE_B430 = 0x4BD0` (19,408 B ≈ 19 KiB)
below the fixed stack top, ~3 KiB past the 4-page (16 KiB) provision
every driver domain carried. The vmm is the largest userland program
in the image (the full guest leg: run loop + census arms + device
models + insn decoder), and its halt census (160-word guest-stack
walk + 256-vector IDT scan, each word through the 4-level `w9_walk`
+ map/copy/unmap read path) is the consumer that crosses the line.
The census faulted early in its walk — the first write past the
guard — so the true demand is deeper than the observed 0x4BD0.

## 2. The fix — `DriverDomainSpec.stack_pages`

- **The field**: every domain declares its stack size in pages; the
  stage-demand preflight counts `spec.stack_pages` and the staging
  loop maps exactly that many zeroed pages below the fixed
  `0x7FFF_FFFF_0000` top (same zeroing idiom, same kept-live rule).
- **The default**: `DOMAIN_STACK_PAGES = 4` — every existing domain
  keeps it (9 loader specs + the pm spec).
- **The vmm**: `VMM_DOMAIN_STACK_PAGES = 16` (64 KiB) — 0xB430
  (~45 KiB) over the deepest observed write; the census's
  unmeasured tail (it never completed) rides the margin.
- **The band**: vmm `stage_span` 3888..3971 → 3888..3983 (demand 83
  → 95 = 78 PT_LOAD + 16 stack + DDENV), inside the same fence
  headroom (3983..4096, 113 slots).

## 3. What this does NOT change

- The stack TOP stays fixed (`0x7FFF_FFFF_0000`) — `tcb_configure`'s
  entry RSP is untouched; only the mapped region below it grows.
- No other domain's demand or band moves (they all keep 4 pages).
- Zero kernel/src, shared/, or frozen-ABI bytes — the spawn machinery
  is init-side; `check-abi-freeze.sh` stays PASS.

## 4. Evidence

- Host pins `kernel/tests/r01a-host/src/r_w14_vmm_stack.rs` (7
  tests): the field + both consumption sites, every-spec-declares
  (9 defaults + exactly one 16-page), the consts + sizing arithmetic
  (0x4BD0 < 0x10000, margin 0xB430), the band/demand/headroom
  arithmetic, the canonical-log bound chain pinned (fault triple +
  terminal-marker miss), the lane doc, bookkeeping.
- K leg: the terminal marker (`[vmm_smoke] exiting; teardown via
  SYS_PROCESS_EXIT`) emitting on the next carrier run is the fix's
  guest-side proof — venue on silicon (no /dev/kvm, no QEMU on this
  box; named, not faked).
