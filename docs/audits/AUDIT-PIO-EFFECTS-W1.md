# AUDIT-PIO-EFFECTS-W1 -- effect-before-retire defect family in the VMM interception layer

Lane `w25-audit-pio-effects` (`lane/w25-audit-pio-effects`), RECORD-ONLY.
Pinned audit point: wave1/integration merge base `42083ca8f` (the lane's
`git merge-base`); every line number below was re-derived live at that
tree, not carried from a sibling audit.

Findings F-PE-1..6 in `docs/tracku/reviews/w25-pio-effects.md`; lane card
`docs/tracku/AUDIT_PIO_EFFECTS_W1.md`; pin module
`kernel/tests/r01a-host/src/r_audit_pio_effects.rs`.

## The family

**Effect-before-retire**: a device-model operation that *consumes* or
*applies* state runs inside an interception leg BEFORE the leg's fallible
architectural retire completes. If the retire door refuses and the leg
re-presents the instruction (or, equivalently, the effect commits while
the reply the guest was owed is lost), the device state and the
architectural state diverge: the consumed byte/flag/latch is gone without
the guest ever seeing the reply, or a replayed instruction drains it a
second time.

F-VR-5 (rev-w25-virtio-dev) established the family on the PIO `in` leg:
ten consuming read sites commit device state ahead of the fallible
`vcpu_reg_write(VCPU_REG_RAX)` writeback. corr-w25-virtio-dev-rev healed
it with the `w25in_stage` replay journal. F-VD-2 (the MMIO write arm)
healed earlier with staged device writes in `w11_mmio_service`.

This audit enumerates EVERY interception leg in
`vmm_smoke/src/linux_leg.rs` plus the consuming surfaces of
`vmm_smoke/src/virtio/*` and `vmm_smoke/src/boot/*`, and classifies each
on three axes: (a) state-consuming vs idempotent, (b) committed before or
after the fallible retire/writeback, (c) replay-safety on writeback
failure.

## Retire model (kernel-side, re-derived)

What "retire" means per exit class, at `42083ca8f`:

- **RIP advance for instruction exits happens kernel-side inside
  `vcpu_run`, before the exit is reported.** VMX:
  `exit_advances_rip` (`kernel/src/arch/x86_64/vmxrun.rs:1508-1544`)
  covers CPUID/HLT/IO_INSTRUCTION/RDMSR/WRMSR/CR_ACCESS (and VMCALL,
  reason 18) and is applied at vmxrun.rs:1258 via
  `vmx::advance_guest_rip`. SVM: `svm_exit_advances_rip`
  (`kernel/src/vm.rs:3381`, IOIO|CPUID|HLT|MSR set) applied at
  vm.rs:3604-3613 from `record.exitinfo2` (IOIO) or `record.nrip`.
- **EPT/NPF exits do NOT advance RIP kernel-side** (both tables exclude
  them) -- userspace retires RIP itself:
  `vcpu_reg_write(VCPU_REG_RIP)` at linux_leg.rs:2989 inside
  `w11_mmio_service`.
- **Consequence**: for IO/MSR/CPUID exits the architectural retire is
  already done when the leg sees the exit; the leg-level fallible calls
  that remain are the *reply* writebacks (`vcpu_reg_write` on RAX/RBX/...),
  whose failure loses the reply but cannot re-execute the instruction --
  the leg answers that failure with `break` (run-loop teardown), not a
  re-presentation. For NPF exits the fallible retire IS the replay gate:
  a failed `vcpu_reg_write(RIP)` returns `false`, the stage is dropped,
  and the instruction re-faults into a re-run of the whole service.

## What can actually fail (reachability)

`vcpu_reg_write` reaches `cap/space.rs:12050-12087` (`vcpu_regs` door)
then `VcpuObject::regs`/`reg_write` (`kernel/src/vm.rs:4119-4249`).
Refusal classes: dead CSpace root / cap not a Vcpu or missing WRITE /
invalid CDT / `VcpuNotFound` / `latch.dying` -> `VcpuDying` /
`run_state != Parked` -> `VcpuNotParked`; then bad reg id, `Nrip` write,
and SVM VMCB writes (RSP/RIP/RFLAGS/sregs only). **GPR writes
(RAX/RBX/RCX/RDX) are infallible on every current backend** (ModelOnly =
array store; VMX = staged `regs.set`; SVM = `frame.rax`), so every
finding whose trigger is a GPR writeback refusal is *structural* -- the
ordering exists, the trigger is unproven (same caveat class as
F-VD-2/F-VR-5). `vcpu_sreg_write` touches the SVM VMCB, so sreg refusals
have a more plausible (still rare) trigger. `gmem_map`, `gmem_unmap`,
`vm_inject_interrupt` (`InjectOccupied` when the staged slot is
occupied), and `vcpu_reg_read` have real, reachable refusals.

## Coverage table -- every interception leg, classified

| leg | site | effectful ops | consuming? | commit vs retire | replay-safe? | verdict |
|---|---|---|---|---|---|---|
| PIO `in` dispatch | linux_leg.rs:22859-23370 | consult `w25in_stage` :22872, then device reads | mixed | effects before `vcpu_reg_write(RAX)` :23365 | yes -- journal-guarded | healed (F-PE-1 residual) |
| `in` consuming reads | :22904 uart RBR (uart16550.rs:420-442), :22908/:22910 `pit.read_data` (pit.rs `status_latch.take()` + `count_latch` release + `high_next` toggle), :22912 `pit2.read` (consumer.rs:532 latch release + toggle), :22944 `rtc.read_data` (rtc.rs REG_C flag clear + UIP), :22961/:22965 `pic.read_cmd` (pic.rs poll-INTA `poll=false` + IRR->ISR), :23238/:23266/:23293/:23327 `io_read` (pci.rs:1040 `isr = 0`) | yes | before writeback | yes -- `w25in_stage` | F-PE-1 |
| `in` idempotent reads | :22885 `pit2.read_port_b` (&self, consumer.rs:567), :22915/:22935 `rtc.index_byte` (&self), :22963/:22967 `pic.read_data` (IMR), :22969/:22971 `read_elcr` (&self), :23082 `w11_cf8.read` (&self, pcihost.rs:152), :23100-23180 `w11/w12/w13 cfg_read` (&self, BAR-probe is write-side), defaults `bus_in_default` | no | n/a | yes | clean |
| PIO `out` dispatch | linux_leg.rs:17805-22858 | uart `reg_write` (THR emit :17845+), PIC/PIT/RTC/PIT2 writes, `w11_cf8.write`, cfg writes :22555-22857, virtio `io_write` :22765/:22790/:22816/:22844, PM1a/SLP latch, CF9 reset, 0x64/0x92 | yes (apply) | effects AFTER retire -- RIP already advanced kernel-side; no leg-level fallible writeback exists in the `out` leg at all | n/a (no replay gate) | clean (mirror note below) |
| MSR `wrmsr` | :23412-23485 | `efer = p1` :23440 shadow commit -> `vcpu_sreg_write(EFER)` :23442; `fs_base = p1` :23459 / `gs_base = p1` :23464 with `let _`-discarded sreg writes; `lapic.write(msr,p1)` :23483 (reg file + EOI + ICR commit) | yes | shadow/commits before the fallible sreg door | shadow diverges on refusal | F-PE-2, F-PE-3 |
| MSR `rdmsr` | :23488-23523 | `lapic.read(msr)` :23498 (no drain); `vcpu_sreg_read` shadow fallbacks | no | two-step retire RAX :23501 then RDX :23521 | partial writeback on refusal | F-PE-5 |
| CPUID | :23383-23397 | `cpuid_result`/`smp::cpuid` (pure table compute, smp.rs:107) | no | four-step short-circuit retire RAX..RDX :23390-23393 | partial writeback on refusal | F-PE-6 |
| MMIO/NPF dispatch | :23526-24036 | `w11_mmio_service` :2833-3002 | mixed | staged write applied :2998-3000 only AFTER `w11_write_gpr` + `vcpu_reg_write(RIP)` :2989 | yes -- stage dropped on `false`, instruction re-faults | clean (F-VD-2 heal verified) |
| MMIO reads | inside w11_mmio_service match | `hpet.mmio_read` (hpet.rs `&self`), `ioapic.mmio_read` (ioapic_guest.rs `&self`, remote-IRR *reflect* not clear), `dev.read` for Rmw/Xchg | no (&self pure) | read runs before RIP retire | yes -- re-run returns same value | clean (F-PE-8 residual note) |
| NPF doorbell legs | :23599-24036 | `notify_decode` (pure), lazy `gmem_map` (fallible), `w11_service`/`w12_service`/`w12_service_rx`/`w13_service`/`w22` paths -> `queue::pop_avail` :931 (`last_avail` advance -- consuming) | yes | service runs after map commit, before the doorbell write re-executes into the mapped page | yes -- write lands once; map failure defers (bounded) | clean (F-PE-7 note) |
| W9 trap page | :23575-23588 | `gmem_unmap` then `gmem_map` (both fallible) | n/a | unmap commits before re-map | failure leaves trap unmapped -> `trap_armed=false` -> census bound | clean (degraded-bounded) |
| HALT/PAUSE | :24036-24829 | `eoi_bus::retire` (:38, one-shot IN_SERVICE clear) -> `ioapic.eoi` (ioapic_guest.rs:421, remote-IRR clear + pend), `pit2.take_irq0`, `pic.raise_line`, `take_*` latch drains behind `vm_inject_interrupt(..).is_ok()` :24563 | yes | mostly consume-AFTER-commit (F-W16XI-REV-1 sanctioned); the ch0 pulse + credit + raise_line commit BEFORE the inject gate | refused inject leaves pulse drained | F-PE-4 |
| staged-inject drain (pre-dispatch) | :17346-17600 | `vm_inject_interrupt` gates `take_*` consumes (:17430, :17550, :17595) | yes | consume after `.is_ok()` commit | yes | clean |
| EXCEPTION / W19Dlvry | :24870-25443 | `vm_inject_interrupt` commits gate the delivery bookkeeping (:25384, :25401) | yes | consume after `.is_ok()` commit | yes | clean |
| EXTERNAL_INTERRUPT | :25443+ | `vcpu_reg_read(RIP)` sample | no | read failure skips the sample | yes | clean |
| TIMER / KICK | :25526+ | census/yield only | no | n/a | yes | clean |
| `Eoi` exit (UNKNOWN p1!=0) | :16436 | `ioapic.eoi(p1)` remote-IRR clear | yes | unconditional; no fallible retire follows | n/a (post-retire equivalent) | clean |
| default `_` / SHUTDOWN / INVALID_INSTRUCTION | :24829/:24864/:25608 | prints, `dump_guest_state`, tight-loop `vcpu_reg_read(RIP)`, park commits | no | n/a | yes | clean |
| `Err(e)` run arm | :25672+ | print + `break` | no | n/a | yes | clean |
| hypercall (VMCALL) | -- | no dedicated leg: VMX reason 18 folds into `exit_advances_rip` and surfaces only via `Unknown`/default; SVM VMMCALL folds kernel-side alike | no | n/a | n/a | clean (no leg exists) |

## Virtio device-model consuming surface

| site | op | consuming? | reached from | guarded? |
|---|---|---|---|---|
| pci.rs:1020-1043 `io_read` | ISR byte at ISR_OFF 0x38 -> `self.isr = 0` :1040 (clear-on-read) | yes | `in` leg :23238/:23266/:23293/:23327 | yes -- `w25in_stage` |
| pci.rs:1050-1075 `io_write` | ISR writes dropped; DEVCFG no-op; `commit_common` (features, queue enable, status reset, MSI-X) | yes (apply) | `out` leg | n/a (no retire after) |
| pci.rs:608 `cfg_read` | BAR probe render, `&self` | no | `in` leg cfg arms | n/a |
| queue.rs:931 `pop_avail` | `last_avail` cursor advance + chain walk | yes | doorbell service fns | yes -- map-then-service order |
| pci.rs:1385 `service_doorbell` | queue engine dispatch | yes | NPF doorbell legs | yes -- same order |
| net/console `service_rx` / `rx_armed` | wire arm + buffer drain | yes | NPF rx doorbell :23779 | yes -- same order |
| guestmem writes via `copy_out`/used ring | device effects | yes | service fns | yes -- post-decode, post-map |

## Findings summary

| id | sev | site | shape |
|---|---|---|---|
| F-PE-1 | n | `in` leg :22859-23370 | journal consult unreachable under `break`-on-failure (:23367); writeback refusal ends the run at the advanced RIP -- the consumed state is lost with the reply, not re-drained. The journal is correct defense-in-depth for a replay the current leg precludes. |
| F-PE-2 | n | wrmsr EFER arm :23440-23442 | `efer = p1` shadow commits before `vcpu_sreg_write(EFER)`; refusal leaves shadow-vs-image divergence (rdmsr serves the shadow :23493). |
| F-PE-3 | n | wrmsr Fs/Gs arms :23459-23479 | `fs_base`/`gs_base` shadows commit with `let _`-discarded sreg writes -- silent divergence, no diagnostic. |
| F-PE-4 | n | HALT wake arm ~:24526-24563 | `park.pit2.take_irq0()` + `tick_credit = 0` + `pic.raise_line` commit before the `vm_inject_interrupt` gate; a refused inject (InjectOccupied is reachable) drains the ch0 pulse while its ioapic source stays latched -- tick accounting diverges, interrupt itself still delivers. |
| F-PE-5 | n | rdmsr arm :23501-23521 | two-step retire: RAX write commits before the fallible RDX write -- a mid-pair refusal leaves EAX written, EDX stale. |
| F-PE-6 | n | CPUID arm :23390-23393 | four-step short-circuit retire -- mid-chain refusal leaves a partially-written result set. |

Verdict: **0C/0M/0m/6n**. The F-VR-5/F-VD-2 family heads are healed at
the pin point; every residual is n-class: confirmed orderings with
structural-or-rare triggers and bounded consequences. No production byte
changed.

## Checked-and-clean surfaces (verified, not assumed)

- `out` leg carries no fallible leg-level retire -- the family ordering
  cannot form there; `io_write`/`cfg_write` errors are bounded-log or
  census-folded, never a replay gate. The cfg-write arm's eager
  `gmem_map` (BAR3) is a fallible call inside an effect path but its
  failure defers to the NPF bound (:23661-23675), it does not replay.
- `w11_mmio_service` staged-write ordering intact: `staged` populated
  through the match, applied :2998-3000 only behind `w11_write_gpr` +
  `vcpu_reg_write(RIP)` success; the file's :2976-2985 claim that all
  `mmio_read`/`xapic_read` impls are `&self`-pure re-verified for every
  dispatched arm (hpet, ioapic incl. remote-IRR *reflect*, Rmw/Xchg
  `dev.read`).
- Inject/ack paths consume behind committed injects everywhere:
  pre-dispatch drain :17430/:17550/:17595, wake arm :24563, W19Dlvry
  :25384/:25401 -- the F-W16XI-REV-1 consume-after-commit convention.
- `pop_avail` validation-before-advance: `last_avail` moves only after
  the chain validates; `Err` parks the queue at NEEDS_RESET, cursor
  unmoved (queue.rs:931-959).
- `ioapic.mmio_read` is `&self` (indirect_read reflects remote-IRR but
  clears nothing); `eoi_bus::retire` is one-shot-consuming but the HALT
  arm applies it only behind its own outcome decisions.

## Honest negatives

- `vcpu_reg_write` on RAX/RBX/RCX/RDX has no failure path on any current
  backend; the door-level refusals (VcpuDying/VcpuNotParked/cap shape)
  would also break the *next* `vcpu_run`, so the replay consequence is
  never observed in practice -- same caveat as F-VD-2/F-VR-5.
- REP INS/OUTS (string IO) re-executes per-iteration at the same RIP by
  construction; the journal key (port,size,rip) covers an `in` replay at
  that key; `out` needs none.
- The nested-virt flap exit (0x8000_0021 skip at :16360+) bounces without
  retiring -- not a replay of the device effect.
- The `w25in_stage` consult at :22872 is *keyed on the full triple*
  (port,size,rip): a replay at a different port/rip correctly falls
  through to fresh reads; the stage also cannot leak across legs since
  `break` ends the run while armed (no stale-value bleed into a later
  leg of the same guest -- the process is the leg).
- Multi-vCPU: `linux_leg` drives a single `vcpu_cptr`; no shared-device
  cross-vcpu replay window exists inside one leg's lifetime.

## Records

- Audit doc: this file.
- Findings: `docs/tracku/reviews/w25-pio-effects.md` (F-PE-1..6).
- Lane card: `docs/tracku/AUDIT_PIO_EFFECTS_W1.md`.
- Pins: `kernel/tests/r01a-host/src/r_audit_pio_effects.rs` --
  defect-state pins for F-PE-2..6 asserting the audited ordering
  (green at lane head, red when a corrective leg heals).
- Sidecar: `kernel/logs/solo-integration/audit-pio-effects.cmd.txt`.
- Evidence: `kernel/logs/audit-pio-effects/`.
- TRACK-U: `| audit-pio-effects |` END row.
