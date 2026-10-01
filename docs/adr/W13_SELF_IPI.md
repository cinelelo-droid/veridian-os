# W13-SELF-IPI: LAPIC ICR decode -- self-IPI delivery + INIT/SIPI named decode

- **Data:** 2026-09-30
- **Estado:** PROPOSTO for this lane (KVM-evidenced; hostile review after landing per wave protocol).
- **Wire surface:** none. The change lives entirely inside `vmm_smoke`
  (`src/boot/consumer.rs` device model + `src/linux_leg.rs` wiring) --
  the leg's own emulated-device state. No syscall, cap, or gmap shape
  changes; `vm_inject_interrupt` is consumed as already shipped (w9).
  No sec.8 amendment, no manifest rebake.
- **Base:** built on the MERGED `impl/w10-guest-tick` head fused onto
  `origin/wave1/integration` (`feat/w13-self-ipi` = wave1 tip +
  `git merge origin/impl/w10-guest-tick`) -- the w12-pit-rtc /
  w12-virtio-net chains and w10's LAPIC model coexist at fused tip.

## Problem

The merged w10 head boot-streams the Alpine guest to
`Freeing unused kernel image (initmem) memory: 2636K` and then parks
IF=1 at `rip=0xffffffff819d2a1f` inside `kernel_init_freeable`. The
guest's own self-test verdict line, verbatim from the canonical log
(`kernel/logs/w10-guest-tick/carrier-release.host-smp1-m512.log`):

```
[guest] remote IPI:  ok
[guest] local IPI:TIMEOUT
```

`local IPI:TIMEOUT` is `apic=nit` selftest territory: the guest wrote
the ICR targeting itself (self shorthand, `shorthand=1` -- and, in the
NMI selftest window, a targeted `__apic_send_IPI_mask({cpu0})` flat
send) and the interrupt never delivered. The w10 lane's `note_icr`
proves the send *arrives* -- `w10 icr v=` census lines fire -- but the
decode covers only DM=Fixed (0) -> `ipi` latch and DM=NMI (4) ->
`nmi_pending`, with a shorthand-0 destination rule that conflates
physical and logical forms (`dest8 & 1 || icrh == 0`). Every other
delivery mode (LowestPriority / SMI / INIT / SIPI / ExtINT) is
silently dropped, the level/trigger fields are unread, and the
consume sites in `linux_leg.rs` drop the latch before the inject
outcome is known -- the F-4 ordering hole the w10 corr lane is closing
on the IRQ legs.

The bound this lane moves: a self-directed IPI (any covered delivery
mode) must actually reach `vm_inject_interrupt`, and every send the
model does not deliver must be accounted by name, not dropped.

## Decision

### 1. Full ICR decode in `con::Lapic` (`note_icr` rewrite)

The existing `note_icr` (the w10 census + self-dest latch) is
extended to a complete, honestly-bounded decode of the ICR write --
one function, both interfaces:

- **Field decode (both halves).** ICRL bits: vector 7:0, delivery
  mode 10:8, destination mode 11 (0 physical / 1 logical), delivery
  status 12 (RO -- model always idle), level 14 (0 deassert / 1
  assert), trigger 15 (0 edge / 1 level), destination shorthand
  19:18. ICRH: xAPIC destination field bits 31:24; the x2APIC
  MSR write consumes the 32-bit destination form in bits 63:32.
- **Destination shorthands.** Self (1) and All-including-self (2)
  resolve to the lone vCPU; All-excluding-self (3) resolves to the
  empty set on a BSP-only model -- counted, never delivered.
- **Shorthand 0 -- targeted form.** Split on destination mode:
  - **Physical** (bit11=0): `dest8 == local_apic_id()` -- the BSP's
    xAPIC ID read from the ID register (reset 0). The w10 head's
    `dest8 & 1` acceptance of a physical dest of 1 is corrected:
    physical-1 names APIC1, which does not exist -- it is counted as
    remote-dropped, matching what the hardware would do.
  - **Logical** (bit11=1): DFR selects flat vs cluster. Flat (the
    guest's model): `dest8 & ldr8 != 0` where `ldr8` is the top byte
    of LDR -- `mmio_sync` gains LDR/DFR reads so the guest's real
    mask programs the check. The unprogrammed-LDR window (LDR=0,
    early boot) falls back to the flat bit-0 convention the w10 run
    proved the selftest relies on (`dest8 & 1`); the fallback is
    named, not hidden. Cluster-model logical sends are a named
    bound -- counted `undecoded` (the destination set is
    UNRESOLVED on this flat model and may well carry the BSP's
    cluster bit), never `remote`. Re-aim (corr-w13-self-ipi):
    was "counted as parked" with no counter (F-W13SIPI-REV-3).
  - `dest8 == 0` (empty mask) is counted dropped -- the w10
    `|| icrh == 0` clause let a send to nobody land on self.
- **Delivery modes.**
  - Fixed (0): latches `ipi` -- the IF-gated self-IPI vector.
    Vector < 16 is a hardware programming error (the low-16 space is
    exceptions, not deliverable vectors): counted `illegal`, not
    latched.
  - LowestPriority (1): on a single-vCPU model the arbitration is
    degenerate -- the only destination is self. Folds into the same
    `ipi` latch as Fixed; `lowest` counted separately so the census
    shows which form the guest used.
  - SMI (2): named-decode, parked -- there is no SMM model; delivery
    would have to leave normal mode entirely.
  - NMI (4): `nmi_pending` latch, delivered unmasked (unchanged w10
    semantics -- the local-IPI NMI selftest path).
  - INIT (5): named-decode, parked -- assert vs deassert split is
    recorded via the level bit in the decode record, but a live INIT
    reset (the BSP entering wait-for-SIPI) is explicitly out of
    scope; there is no second processor state to reset.
  - SIPI (6): parked -- no APs exist to wake.
  - ExtINT (7): named-decode, parked -- real ExtINT asserts the INTR
    pin and takes its vector from the i8259 PIC, which this leg
    logs-but-does-not-model; the LINT0/LINT1 ExtINT-wiring check is
    read into the model (mmio_sync gains both LVT LINT entries) and
    the decode is counted, but no vector is synthesized.
  - Reserved (3): counted `illegal`.
- **Level/trigger.** Edge semantics are the live path (ICR writes
  are send edges; Fixed/NMI/INIT-deassert are spec-edge). Level
  (trigger=1) applies only to INIT-assert -- decoded into the record,
  modeled as the named park above. Trigger=1 on non-INIT sends is a
  misprogrammed shape: delivered as spec-ignored edge but counted
  `illegal` -- and ONLY there: the disposition tally is a
  partition (malformed > undecoded > remote > mode dispatch;
  re-aim corr-w13-self-ipi, F-W13SIPI-REV-2).
- **Enable gates on the ICR surface.** The latch peeks/takes
  honor the enables `due()` enforces on the timer latch:
  `IA32_APIC_BASE` bit 11 -- or the x2APIC bit the guest paired
  it with (an EN=0/EXTD=1 store is a silicon-illegal combination
  the model carries verbatim but reads as live for the ICR door)
  -- plus the guest's *programmed* `SVR` bit 8. The SVR leg keys
  on the guest's own program (an explicit MSR write, or a nonzero
  stub-page value the poller can prove; an all-zero page is
  indistinguishable from never-programmed): the never-programmed
  fixture window reads live, an explicit disable closes the
  surface without clearing the latch. Re-aim
  (corr-w13-self-ipi, F-W13SIPI-REV-1).
- **ICR read-back.** The 0x830 store keeps both halves (lo in the
  reg file, hi in `icr_hi`); a read restores `icr_hi << 32 | lo`
  with delivery-status bit 12 masked RO-idle -- stored, never
  echoed (corr-w13-self-ipi, F-W13SIPI-REV-4).
- **Vectors 16..31 on the inject door.** The decode admits
  Fixed/LowestPriority IPI vectors 16..31 (only vector < 16 is
  the hw programming error); the shared `vm_inject_interrupt`
  door encodes `vector < 32` as ty=3 -- the hardware-exception
  class -- while silicon would deliver a 16..31 IPI as a normal
  interrupt. The intersection is named here: on this model those
  vectors ride ty=3; the guest's real IPI traffic sits at >=32.
  Re-aim (corr-w13-self-ipi, F-W13SIPI-REV-8).
- **Consume ordering (F-4).** The leg's want_vector chain moves to
  peek -> inject -> consume-on-ok: `lapic.due()`/`peek_ipi()`/
  `nmi_pending()` decide the vector; `vm_inject_interrupt` runs;
  `take_nmi`/`take_ipi`/`take_due` consume only on `is_ok()`. A
  failed inject leaves the latch set -- same invariant the
  `corr/w10-guest-tick` F-4 fix lands on the IO-APIC legs. The w10
  pin anchors (`lapic.take_nmi()`, `lapic.due()`, `take_ipi`,
  `fn note_icr`, `MMIO_ICRL`, `w10 icr v=`) are preserved verbatim --
  the calls move behind the commit leg, they are not renamed.
- **Census.** `icr_tally()` exposes
  `(seen, fixed, lowest, nmi, parked_smi/init/sipi/extint, remote,
  undecoded, illegal, last)`; the leg prints a `w13 icr` decode
  line (mode + disposition) beside the existing `w10 icr v=` line
  -- the serial evidence now shows *which* delivery mode each
  send carried and where it went, not just that a send arrived.
  The tally is a partition: every send lands in exactly one
  bucket (corr-w13-self-ipi, F-W13SIPI-REV-2).

### 2. Carried bounds (unchanged, named)

- **ICRL dedup poll bound.** `mmio_sync` detects a send by
  `icrl != 0 && icrl != mmio_icrl_last` -- two consecutive ICRL
  writes of identical value collapse to one send. A same-value
  resend is invisible to a poller without delivery-status tracking;
  bound stands (the self-NMI selftest uses distinct vectors).
- **TPR/priority arbitration.** Not modeled -- single destination,
  single pending latch per class; task-priority gating named parked.
- **EOI/IRR/TMR/ISR.** Reg-file storage only -- edge injection has no
  in-service bit to retire; `local IPI:TIMEOUT` does not depend on
  EOI delivery.
- **Delivery-status bit (ICR.12).** Always reads idle -- the model
  has no in-flight state to report; the mask is applied on read
  (the stored bit is kept verbatim, never echoed).
  Re-aim (corr-w13-self-ipi, F-W13SIPI-REV-4).

### 3. Parked items (named, not dropped silently)

- Live INIT reset (BSP -> wait-for-SIPI transition) -- needs SMP
  state; out of scope per work order.
- SIPI delivery -- no APs.
- SMI -- no SMM model.
- ExtINT delivery -- needs the i8259 PIC vector path (PIC is
  log-only); the LINT-wiring state is read, the delivery parked.
- Cluster-model logical destination decode -- flat model only;
  DFR cluster sends count `undecoded` (unresolved destination),
  never `remote` (re-aim corr-w13-self-ipi, F-W13SIPI-REV-3).
- x2APIC logical cluster/mask formula -- the guest declines x2APIC
  (`IRQ remapping doesn't support X2APIC mode`), so the xAPIC flat
  path is the live one; the x2APIC MSR write to `LAPIC_ICR` shares
  the same decoder and its logical form decodes per the x2APIC
  cluster/mask shape when LDR carries it.

### 4. Rejected alternatives

- **A second inject path / parallel interrupt model.** The work
  order forbids it outright; the ICR latches ride the same
  `vm_inject_interrupt` door and the same IF gate as the w10 tick.
- **Modeling delivery-status polling to catch same-value resends.**
  The stub page is guest RAM -- there is no write trap; status-bit
  emulation would let the guest's re-send be observed only if the
  guest polls the DS bit, which the boot path does not. Costlier
  machinery for zero evidence gain.
- **Delivering INIT/SIPI anyway.** A BSP INIT-reset emulation would
  have to fabricate register-reset + wait-for-SIPI semantics for a
  processor that has no sibling -- a fake signal that answers the
  send but teaches the guest nothing true. Named park is honest.
- **Fixing the `|| icrh == 0` and physical-dest over-acceptance by
  keeping them.** They over-deliver (a send to APIC1 landing on the
  BSP is a model lie); the guest's real sends are covered by the
  honest decode, so the loose clauses are corrected, not preserved.

## Evidence protocol

Run `tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host
--smp 1 --memory 512 --release`; capture verbatim under
`kernel/logs/w13-self-ipi/`. Success shape: `local IPI:` no longer
reads `TIMEOUT` (the self-NMI/fixed self-IPI lands), or the boot
streams past `kernel_init_freeable` to a new park point named
verbatim. If the park point does not move, the lane doc says so --
never fabricate progress.
