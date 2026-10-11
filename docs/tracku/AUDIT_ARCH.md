# w25-audit-arch -- hostile deep audit of kernel/src/arch/

Lane `w25-audit-arch`, branch `audit/w25-arch`, fork `0fb12701d`
(`wave1-integration` tip at fork; `origin/wave1-integration` and
`origin/wave1/integration` identical). Audited subtree:
`kernel/src/arch/` -- 21_661 loc across 25 `.rs` files at the fused <!-- Re-aim (merge-rev-audit-arch integrator) -->
tip (x86_64 platform internals: vmx/svm entry arms, idt, lapic,
paging-adjacent EPT/NPT tables, cpu init, syscall entry asm-adjacent
code). Record-only: the lane's window commits zero `kernel/src`
bytes; every defect lands as an OPEN finding plus an armed
`defect_arch*` pin in `kernel/tests/r01a-host/src/r_audit_arch.rs`.

## Scope

Deep-walk spine (every line read cold, 11 files / 5_055 loc):
`arch/mod.rs` (66), `x86_64/mod.rs` (304), `context.rs` (571),
`gdt.rs` (281), `tss.rs` (152), `idt.rs` (745), `interrupts.rs`
(1_089), `ioapic.rs` (243), `pic.rs` (30), `timer.rs` (114),
`syscall.rs` (1_460). Sweep-verified surface (pattern-driven reads
of every suspect site in context): `vmx.rs` (3_245), `svm.rs`
(2_349), `vmxrun.rs` (1_644), `smp.rs` (2_633),
`smp_bootstrap_model.rs` (1_178), `bootstrap_slot.rs` (1_108),
`pre_if_hpet.rs` (1_568), `hpet_temp_enable.rs` (818),
`tsc_hpet_calibration.rs` (755), `pre_if_pm_timer.rs` (679),
`bootstrap_deadline.rs` (330), `hypervisor/` (299), plus the
remaining model legs -- every `let _ =` on a typed result, every
`.expect(`/`.unwrap(` arm, every privileged-instruction capability
gate, every bounded-structure push, and every state-transition
re-check site was visited individually. Prior-coverage exclusions
honored: the F-ITA-REV `reply_owed` gate in `syscall.rs` (:658) and
the vm-runloop F-VR-1..7 family in `vmx.rs`/`svm.rs` arms -- all
MERGED, verified, not re-minted.

## Method

Read the subtree cold; derive candidate defects; verify each against
the actual blob: quote the real code, check siblings for the
violated convention, confirm reachability, then mint or drop.
Severity letters: c=critical / M=major / m=minor / n=nit.
`let _ =` discards claimed honest were checked against the callee's
Err arms (e.g. `ioapic::configure_irq` can only fail at
`irq >= 120`, so the `let _ =` at `mod.rs:290-292` on lines 1/4 is
provably infallible and NOT minted). Bounded-vec `push` discards
checked against the declared cap. Unwrap/expect arms checked for
documented invariants.

## Verdict

**0c / 0M / 3m / 2n** -- five OPEN findings.

## Findings

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-ARCH-1 | m | VPID bump allocator clamps to `0xffff` instead of refusing: at allocation #65_535 the counter yields `0xFFFE -> vpid 0xffff`; #65_536 and every later allocation re-issue the SAME `0xffff` tag, silently aliasing a retired VMCS's VPID with a live one -- the exact collision the allocator's contract ("never reused within a boot") exists to prevent. | `kernel/src/arch/x86_64/vmx.rs:447` | fix lane pending | OPEN |
| F-ARCH-2 | m | The halt-swallow arm discards the `vmwrite_field(0x4824, ...)` Result -- the file's ONLY unchecked vmwrite (every sibling propagates or and_then-chains) -- then clears the local `intst` shadow unconditionally. On a refused write the deliverability gate computes on a cleared shadow while the VMCS still reports block-by-STI/MOV-SS: an injected event under armed blocking bits fails VM-entry. | `kernel/src/arch/x86_64/vmxrun.rs:613-615` | fix lane pending | OPEN |
| F-ARCH-3 | m | `calibrate_lapic_timer` spins unbounded on PIT channel-2 OUT (`while (inb(0x61) & 0x20) == 0 { spin_loop }`) while the file's own `icr_wait_idle` enforces `ICR_DELIVERY_SPIN_LIMIT` -- a dead/missing PIT ch2 wedges the BSP silently at calibration with no timeout, no counter, no diagnostic. | `kernel/src/arch/x86_64/smp.rs:737-739` | fix lane pending | OPEN |
| F-ARCH-4 | n | `pkru()` probes CPUID leaf 7 (`__cpuid_count(7, 0)`) without the `max_leaf >= 7` gate the sibling `init_fpu` applies at :387-388 for the same leaf; on a sub-leaf-7 CPU the query aliases leaf-0's ecx (vendor bytes `ntel` -- bit 3 SET) and passes the PKU-present check. Only the never-armed CR4.PKE second gate keeps `rdpkru` from executing. | `kernel/src/arch/x86_64/context.rs:466` | fix lane pending | OPEN |
| F-ARCH-5 | n | The HPET model silently truncates bounded write/config traces: `let _ = self.stores.push((offset, value));` (`Vec<_,8>`) and `let _ = timer_cfgs.push(0)` (`Vec<_,32>` inside `for _ in 0..timer_count`) -- an >8-write protocol or a timer_count > 32 loses tail entries with no count, so `store_trace()`/`timer_cfgs.get` consumers read a silently shortened sequence. | `kernel/src/arch/x86_64/hpet_temp_enable.rs:310` (+:268) | fix lane pending | OPEN |

### F-ARCH-1 (m) -- vpid_alloc saturates into a live alias

`kernel/src/arch/x86_64/vmx.rs:443-448`: <!-- Re-aim (merge-rev-audit-arch integrator) -->

```rust
static NEXT_VPID: AtomicU64 = AtomicU64::new(0);
fn vpid_alloc() -> u16 {
    (NEXT_VPID.fetch_add(1, Ordering::Relaxed) + 1).min(0xffff) as u16
}
```

The comment above declares the contract: "a monotonic bump over the
16-bit tag space, never reused within a boot, so a retired VMCS's
tag can never alias a fresh VMCS's and no INVVPID is owed on
EPTP/VPID reuse". The `.min(0xffff)` clamp breaks it at the
boundary: when `fetch_add` returns `0xFFFE` the call yields
`0xffff`; when it returns `0xFFFF` the sum `0x1_0000` clamps back
to `0xffff` -- and every allocation after that also yields
`0xffff`. VMCS #65_535 and #65_536 (and all later) share one VPID,
so a stale INVVPID-free translation tagged `0xffff` can alias
across distinct VMCSs -- silently, with no assert, log, or
refusal. The comment's carve-out ("saturation past 65,535 ...
outside this arm's envelope") is off by one: the collision begins
AT allocation #65_536, and the failure mode is an alias, not a
refusal. Heal: make the bump refuse once the tag space is
exhausted (checked path returning `Option<u16>`/`Result`, or a
saturating refusal that keeps `0xffff` single-issuance), never a
clamp that reissues.

### F-ARCH-2 (m) -- discarded vmwrite + unconditional shadow clear

`kernel/src/arch/x86_64/vmxrun.rs:613-615`:

```rust
let _ = vmx::vmwrite_field(0x4824, guest_intst & !0x7);
intst = guest_intst & !0x7;
```

`vmwrite_field` returns `Result<(), VmxError>` (:2621). Every other
call in the file propagates (`:870`, `:879`, `:881`, `:915`,
`:1595-1602`) or and_then-chains (`:984-992`, `:1436-1439`); this
is the sole `let _ =`. The defect is the ordering, not merely the
discard: `intst` is re-masked whether or not the VMCS write
landed, so the `intst & 0b0111 == 0` deliverability gate below can
read a cleared shadow while the guest-interruptibility field still
carries blocking bits -- an injected event under armed
block-by-STI/MOV-SS fails VM-entry. Heal: gate the shadow update on
the write's success (or propagate `?` like the siblings) so the
local copy can never diverge from the VMCS.

### F-ARCH-3 (m) -- unbounded PIT ch2 poll in calibrate_lapic_timer

`kernel/src/arch/x86_64/smp.rs:737-739`:

```rust
while (inb(0x61) & 0x20) == 0 {
    core::hint::spin_loop();
}
```

The same file's `icr_wait_idle` (:2411+) loops on the same class of
hardware-status bit under `ICR_DELIVERY_SPIN_LIMIT` with a timeout
counter and a serial diagnostic -- the declared convention. The
PIT-ch2 poll has no bound: firmware that never raises OUT2 (dead
PIT, channel absent, gate-2 misconfigured) wedges the BSP forever
inside `init_interrupts -> calibrate_lapic` with no counter, no log
line, and `LAPIC_TICKS_10MS` never stored. Heal: bound the spin
(same limit-idiom as `icr_wait_idle`), count the timeout, and fail
calibration observably (panic or `0` sentinel + log) instead of an
invisible hang.

### F-ARCH-4 (n) -- pkru() leaf-7 probe lacks the max_leaf gate

`kernel/src/arch/x86_64/context.rs:466`:

```rust
let res7 = core::arch::x86_64::__cpuid_count(7, 0);
if res7.ecx & (1 << 3) == 0 {
```

The sibling `init_fpu` gates the identical probe at :387-388:
`let max_leaf = core::arch::x86_64::__cpuid(0).eax; if max_leaf >= 7`.
On a CPU whose basic max leaf is < 7 the leaf-7 query returns the
highest basic leaf's output (leaf 0): ecx carries the vendor bytes
`ntel` (0x6c65746e) -- bit 3 is SET, so `pkru()` proceeds past the
PKU check. Execution is still guarded today by the CR4.PKE bit-22
read that follows (the kernel never arms PKE), so the #UD window is
dormant -- but the capability gate the file declares for leaf-7
probes is missing here. Heal: run the same `__cpuid(0)` /
`max_leaf >= 7` gate before the leaf-7 query (or share a cached
max-leaf), matching the sibling.

### F-ARCH-5 (n) -- HPET model truncates bounded traces silently

`kernel/src/arch/x86_64/hpet_temp_enable.rs:310` and :268:

```rust
let _ = self.stores.push((offset, value));   // stores: Vec<(u64,u64), 8>
...
let _ = timer_cfgs.push(0);                  // timer_cfgs: Vec<u64, 32>
```

`FakeHpetRegs.stores` is `heapless::Vec<(u64, u64), 8>` (:253) and
`timer_cfgs` is `heapless::Vec<u64, 32>` (:252). `write_u64`
discards the push Result on every MMIO write; the constructor loops
`for _ in 0..timer_count` discarding each `push(0)`. A protocol run
issuing more than 8 writes, or a `timer_count > 32`, drops tail
entries silently -- `store_trace()` (:340, consumed by the <!-- Re-aim (merge-rev-audit-arch integrator) -->
sequence-verifier tests at :802-808) then reports a shortened
write sequence and `timer_cfgs.get(idx)` falls back to `0`. The
model's own bound makes the discard a fidelity hole rather than a
harmless cap. Heal: count (or assert on) refused pushes, or size
the vecs to the protocol's worst case and `debug_assert!` no drop.

## Census at pin point

Re-derived live at this lane's pin point (post-admit values):

| Cell | Value |
|------|-------|
| TRACK-U `\| ` rows | 1_280 (1_279 at fork + 1 this lane's END row) |
| `pub mod ` decls in lib.rs | 1_494 (1_493 at fork + 1 this lane's END decl) |
| `fn defect_` sites over kernel/tests/r01a-host/src/*.rs | 1_688 (1_683 at fork + 5 self-authored) |
| kernel/src dir_loc (`.lines()` wc-style) | 175_826 |
| arch subtree dir_loc | 21_661 |
| deep-walk spine | 5_055 loc / 11 files |

## Evidence

`kernel/logs/w25-audit-arch/` -- `census.txt` (live recounts at the
pin point), `sites.txt` (defective sites verbatim + honest
negatives), `suite.log` (own-module gate run). Sidecar gate receipt:
`kernel/logs/solo-integration/w25-audit-arch.cmd.txt`.

## Corrective addendum (corr-w25-arch)

Lane `corr/w25-arch` (PR to `wave1-integration`, open -- do not
merge) heals all five findings. Every armed `defect_archN_*` assert
in `kernel/tests/r01a-host/src/r_audit_arch.rs` now holds against
the healed tree.

| id | status | closure |
|----|--------|---------|
| F-ARCH-1 | CLOSED | `vpid_alloc` returns `Option<u16>` and REFUSES once the bump reaches past the 16-bit tag space (`next >= 0xffff` -> `None`); `0xffff` issues exactly once. `Vmcs::new` maps the refusal to typed `VmxError::VpidTagSpaceExhausted` (new error variant) -- a retired VMCS's tag can never alias a live one. |
| F-ARCH-2 | CLOSED | The halt-swallow arm's `vmwrite_field(0x4824, ...)` propagates typed via `vmx_err_to_vmm` like every sibling call in the file, and the local `intst` shadow clears only after the write succeeds -- the deliverability gate can no longer compute on a shadow diverged from the VMCS. |
| F-ARCH-3 | CLOSED | `calibrate_lapic_timer`'s PIT channel-2 OUT poll is bounded at `ICR_DELIVERY_SPIN_LIMIT` (the `icr_wait_idle` idiom): a timeout increments `PIT_CH2_TIMEOUTS`, logs the drop, and leaves `LAPIC_TICKS_10MS` at its 0 sentinel so `setup_local_timer` refuses observably instead of the BSP hanging silently. |
| F-ARCH-4 | CLOSED | `pkru()` runs the same `__cpuid(0)` / `max_leaf >= 7` gate `init_fpu` applies at :387-388 before the leaf-7 query -- a sub-leaf-7 CPU's aliased leaf-0 bytes can no longer false-positive the PKU-present check. |
| F-ARCH-5 | CLOSED | `FakeHpetRegs` counts entries the bounded traces refuse in `timer_cfgs_dropped` / `stores_dropped` -- `store_trace()` and `timer_cfgs.get` consumers can distinguish a truncated sequence from a complete one; no `let _ =` discard remains on either push. |

Defect pins: `defect_arch1_vpid_clamp_reissues_tag`,
`defect_arch2_vmwrite_shadow_unconditional`,
`defect_arch3_pit_poll_unbounded`,
`defect_arch4_pkru_leaf7_ungated`,
`defect_arch5_hpet_trace_push_discard` -- all GREEN at the lane
head. The verbatim-site and census record cells were re-aimed to
the healed literals under `// Re-aim (corr-w25-arch)` tags; defect
fn bodies stay byte-verbatim. Ledger rows F-ARCH-1..5 flipped
`| fix lane pending | OPEN |` -> `| corr-w25-arch | MERGED |`
in-lane (assignee + status cells only). Evidence:
`kernel/logs/corr-w25-arch/`; sidecar
`kernel/logs/solo-integration/corr-w25-arch.cmd.txt`; host pin
`kernel/tests/r01a-host/src/r_corr_w25_arch.rs`; corr doc
`docs/tracku/CORR_W25_ARCH.md`.
