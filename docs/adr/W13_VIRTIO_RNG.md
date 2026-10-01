# W13 -- virtio-rng device model for the Linux-guest leg

Lane `w13-virtio-rng`, branch `feat/w13-virtio-rng` off
`wave1/integration` @`02672b72b`. Status: implemented (device model
+ leg wiring + host pins); guest probe evidence state recorded in
`docs/tracku/W13_VIRTIO_RNG.md`.

## Problem

The Alpine bzImage boots under `vmm_smoke/src/linux_leg.rs` to
`Calibrating delay loop` (w9) and, since the `w11-virtio-blk` and
`w12-virtio-net` chains, sees a scratch block device and a null-wire
NIC -- but no entropy source. The guest has virtio-net (w12),
virtio-blk (w11), PIT/RTC, HPET, IO-APIC, PIC, LAPIC tick/ICR, and a
16550 UART with RX -- yet nothing feeds `/dev/hwrng` or the kernel
entropy pool (`getrandom`, ssh key material, any later TLS). virtio-rng
is the standard PCI virtio device guests probe for exactly this; the
virtio PCI transport (`vmm_smoke/src/virtio/pci.rs`), the
split-virtqueue engine (`queue.rs`), the `GuestMem` flat-slice
accessor, the mechanism-1 CF8/CFC host bridge, and the flat guest-RAM
window all exist on the merged tip -- the missing piece is the spec
5.5 device on top plus its bus wiring.

## Decision

1. **`vmm_smoke/src/virtio/rng.rs`** -- a `VirtioRng<'a>` model in
   the exact `blk.rs`/`net.rs` pattern: it wraps
   `VirtioPciDevice<'a, 1>` (the single requestq -- the spec assigns
   exactly one queue, index 0) and adds the spec 5.5.6 fill/drain
   service. No second virtqueue implementation --
   `pop_avail`/`complete`/`needs_irq` come from `queue.rs`, notify
   decode / MSI-X decision / NEEDS_RESET latching from `pci.rs`.
   `forbid(unsafe_code)`, `no_std`, no alloc.

2. **Guest-visible contract**:
   - PCI: vendor `0x1AF4`, device `0x1044` (`0x1040 + 4`), class
     `0xFF 0x00 0x00` (unclassified / "others" -- what QEMU's
     `virtio-rng-pci` reports via `PCI_CLASS_OTHERS`; entropy has no
     spec-assigned class), non-transitional subsystem `0x0044`
     (transport-derived).
   - Virtio device id 4, non-transitional modern device
     (`VIRTIO_F_VERSION_1` in the offered transport set) -- the
     transitional id `0x1005` is rejected below.
   - Offered device features: **none** -- spec 5.5.1 defines no
     feature bits for entropy; the offered mask is the transport set
     (`VERSION_1 | INDIRECT_DESC | EVENT_IDX`) alone. A driver
     requesting any device bit gets the transport's spec-rejection
     (`FeaturesRejected`, FEATURES_OK withheld, device clean).
   - Device config: **none** -- spec 5.5.1 defines no device-specific
     configuration; `RngDeviceCfg` is the zero-byte image, the
     DEVICE_CFG capability reports length 0, and every read in the
     region returns the transport's defined zeros (devcfg writes stay
     the defined no-op).
   - One queue: the requestq (index 0), depth-128 max.

3. **Requestq service** -- pop one validated chain, gate the whole
   chain before a byte moves (every real descriptor must be
   device-writable -- spec 5.5.6 posts *buffers the device fills*;
   `DescNotWritable` on any readable desc), then fill each posted
   span from `backend.fill` chunked through a 512-byte stack bounce
   buffer (`GuestMem::copy_in` per chunk), complete the chain with
   `used.len` = bytes written guest-side, and evaluate the queue's
   interrupt decision. Queue-empty idles -- a doorbell with nothing
   posted yields an idle step, never a violation. Malformed chains
   are counted, not crashed: engine violations come back as named
   `Transport(Queue(..))` errors, latched.
   - **Short fill is an outcome, not a violation**: a backend that
     returns fewer bytes than the span (or 0 -- the drained-source
     case) ends the chain early; `used.len` tells the driver exactly
     what landed and the rest of the buffer stays untouched. The
     deterministic leg source never short-fills; the semantic exists
     so a real entropy feed can honestly report "nothing right now"
     rather than blocking or fabricating.
   - No status byte exists in the rng shape -- completion *is* the
     answer.

4. **Backing: `RngBackend` trait** -- `fill(&mut self, dst: &mut
   [u8]) -> usize` (bytes produced, `<= dst.len()`, 0 = nothing right
   now). The K leg binds **`W13Entropy`: a seeded xorshift64\* PRNG
   keyed off the named constant `W13_RNG_SEED`
   (`0x5713_5EED_D11C_E47E`) -- DETERMINISTIC and NON-CRYPTOGRAPHIC by
   construction**. Named verbatim because the distinction is the
   whole contract: this lane grows the virtio *control* surface the
   guest probes (PCI enumeration, negotiation, queue fill/drain,
   interrupts), it does not grow an entropy claim. No
   `/dev/urandom` read path exists on this leg and none is added --
   the leg has no host-entropy door and inventing one silently would
   be worse than naming the bound. Nothing in the model, the leg,
   the docs, or the census claims hardware entropy -- never
   fabricated. A real feed is the named parked leg: swap
   `W13Entropy` for a genuine source (a seeded-pool lane, a hardware
   RNG leg, or an honestly-delegated host read) without touching the
   model. Host pins bind a fixed-pattern source and a bounded
   scripted stream.

5. **Leg wiring** (`linux_leg.rs`) -- the third device rides the
   w11/w12 plumbing unchanged in kind:
   - The device sits at **bus 0 dev 4 fn 0** -- the next virtio-pci
     function slot after net's 00:03.0. `w11_cfg_decode` gains the
     `W13_PCI_DEVNO` arm (`2` = rng), keeping its name and shape.
   - The cfg read/write helpers are already device-generic --
     `w12_cfg_write`/`w12_cfg_read` take a `W12PciDev` view, which
     gains a `Rng` arm forwarding to `VirtioRng`'s transport; tag
     `"w13"`.
   - **BAR3 pin**: rng's internal BAR3 page pins at `ram_size +
     W13_BAR3_PIN_OFF` with `W13_BAR3_PIN_OFF = 0x2000` -- one page
     above net's `0x1000` pin (blk owns `+0`), so the three MSI-X
     pages never alias inside the flat window. Same eager gmem-commit
     + shadow-echo semantics, per-device state.
   - **Notify BAR**: one doorbell page (the single requestq) --
     blk's single-cursor scheme, not net's bitmask: `w13_notify_gpa`
     re-keys on BAR rewrite, the page is gmem-mapped lazily on first
     NPF, the same bounded map-failure bound applies.
   - **Per-exit poll**: the requestq drains on every serviced exit
     (doorbell advisory) gated on `queue_engine(Q_REQ)` live and
     `!needs_reset` -- a missed kick can never stall a fill.
   - The flat window's index-0 `KERNEL_GPA` hole is declared to the
     model the same way (`set_mem_gap`): a descriptor overlapping it
     fails `RngError::MemGap`, never writes through a scratch
     stand-in.
   - **Interrupts**: used-ring notification rides the SAME merged
     inject door net/blk ride -- MSI-X `InjectDecision::Inject{data}`
     becomes `vm_inject_interrupt(vm_cptr, data)`; `Masked`/`Unmapped`
     /`Disabled` complete chains silently per spec (ISR still sets).
     INTx is not wired on this VMM (the blk ADR's bound -- no
     PCI-IRQ-through-PIC/IO-APIC model exists) -- never a second path.
   - **Census**: a `w13 done:` line joins the union block --
     `rng_present=`/`rng_fills=`/`rng_bytes=`/`rng_needs_reset=`/
     `rng_notify=` (the deterministic source's ledger plus the leg
     arm state; same census-print shape as net's).

6. **Error rulings** (the same two-class split the hostile suite
   pins on console/vsock/blk/net): every *routed* guest protocol
   violation is a named `RngError` plus `DEVICE_NEEDS_RESET` --
   device-readable desc on the requestq (`DescNotWritable`),
   descriptor overlapping the unbacked window hole (`MemGap`), and
   the transport's own notify/queue violations passed through as
   `Transport(..)`. *Execution* outcomes stay completions -- a
   backend short fill or drained source completes with what landed.
   Unroutable accesses (decode gated off, GPA outside the notify
   window) pass through as transport errors with the device clean.

## Rejected alternatives

- **Transitional PCI id `0x1005`** -- the work order allows either;
  transitional exists for drivers without `VIRTIO_F_VERSION_1`
  support, but this transport is modern-only (VERSION_1 is mandatory:
  `FeaturesRejected` without it) and the merged net/blk functions are
  non-transitional `0x1040 + id`. Rejected: `0x1044` matches the
  merged convention exactly; a transitional id would advertise a
  legacy surface this transport cannot serve.
- **virtio-mmio (no PCI)** -- `queue.rs`'s `GuestMem` needs the flat
  VA window and the mmio trap-and-emulate path would be a second,
  parallel doorbell/BAR story duplicating the reviewed PCI plumbing.
  Rejected: strictly more machinery, and the "no second virtqueue
  implementation" constraint argues for the same transport too.
- **A `/dev/urandom` or getentropy read path in the leg** -- the leg
  has no host-entropy door today and the work order forbids adding
  one ("no /dev/urandom read path unless the leg already has one").
  Rejected: the honest named source is `W13Entropy` (xorshift64* --
  NON-CRYPTOGRAPHIC, named verbatim); a silent host read would bury
  the honesty requirement the ADR exists to record.
- **A scripted fixed-size entropy blob replayed cyclically** -- a
  bounded byte stream works (pins bind one) but a short repeating
  pool makes the stream's cycle observable in `used` payloads and
  conflates "source drained" with "end of buffer". Rejected for the
  leg backend: the seeded PRNG is unbounded, reproducible run-over-run
  for log diffing, and honestly named deterministic.
- **Claiming real entropy** -- rating the xorshift output as entropy
  for `getrandom` purposes, or naming it "hardware" anything.
  Rejected: fabricated claims are worse than parked functionality; the
  source's status is named verbatim NON-CRYPTOGRAPHIC everywhere it
  is documented.
- **Kernel-side device** -- same ruling as w11-blk/w12-net:
  `vmm_smoke` is test-domain; zero frozen-ABI change is a lane gate.
- **Doorbell-driven service** -- same ruling as w11-blk/w12-net:
  per-exit poll on the requestq makes kicks advisory.

## Remaining bounds (stated, not hidden)

- **The entropy is deterministic and non-cryptographic** --
  `W13Entropy` is xorshift64* keyed off the public constant
  `W13_RNG_SEED`; every boot produces the identical byte stream. The
  guest's entropy pool gets *bytes*, not *entropy*: anything the
  guest would use it for (key generation, getrandom hardening) is a
  named parked leg pending a real feed. Non-negotiable naming:
  NON-CRYPTOGRAPHIC here, in the lane doc, in the sidecar, and in
  the census comment -- never fabricated.
- **INTx interrupts undeliverable** -- same bound as net/blk: no
  PCI-IRQ-through-PIC/IO-APIC model exists. MSI-X-armed
  `Inject{addr,data}` only; `Masked`/`Unmapped`/`Disabled` complete
  chains silently per spec (ISR bit still sets).
- **BAR3 probe-lookalike wedge** -- the shared helper inherits the
  blk chain's named bound: a *real* base write whose address bits are
  all-ones-in-mask (`0xFFFF_F000`) classifies as a size-probe -> no
  commit -> MSI-X NPF wedge while queue service continues. Reachable
  only for a `0xFFFFFxxx` base -- the ROM-space pattern no real
  allocator picks.
- **BAR3 rewrite can never remap** -- a second base write retries the
  window map at the already-occupied pin VA (`SYS_VSPACE_MAP_FRAME`
  refuses occupied VAs), fails the named log, and the first committed
  GPA stands while cfg read-back still echoes the new shadow base.
  One-shot BAR semantics -- a conformant enumeration writes a BAR
  once.
- **Dead `eager map failed` NPF arm** -- the rng BAR3 NPF guard is
  unreachable code (the committed-gpa latch is only assigned in the
  success branch); the real failure mode (NPF on a base that failed
  to map) falls through to the generic ept-repeat bound. Harmless --
  stated, not removed (carried from the blk/net chains' ADRs
  verbatim).
- **Guest probe bound** -- Alpine's `linux-virt` builds
  `CONFIG_HW_RANDOM_VIRTIO=m` (module); with no initramfs/module
  loader in this guest, no `virtio_rng` bind line can appear even
  after the tick unblocks PCI enumeration. Device presence is proven
  VMM-side (the PCI function responds, the transport negotiates); the
  `virtio_rng` probe line is parked with the named blocker in
  `docs/tracku/W13_VIRTIO_RNG.md` -- never fabricated.
- **The carrier boot's PCI leg is served by the modeled host
  bridge** -- [corrected by corr-w13-virtio-rng: the original
  bullet read "parked on the OOM frontier ... the guest parks at
  `Calibrating delay loop` first-tick bound; the PCI enumeration
  window is a later leg" -- contradicted by the committed log,
  which shows `pci_direct_probe` ran and died at
  `pci_sanity_check` on the unmodeled 00:00.0 host bridge]. The
  corr lane models 00:00.0 (i440FX-class: `0x8086`/`0x1237`/
  rev `0x02`/class `0x0600`) through the same `w11_cfg_decode`
  arm -- the sanity check lands, and enumeration sees `00:04.0`
  id `0x1044`; the module-loader bound above still parks the
  `virtio_rng` bind line -- never fabricated.
