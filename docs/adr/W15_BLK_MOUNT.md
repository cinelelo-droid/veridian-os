# ADR W15_BLK_MOUNT -- the virtio-blk bind / block-I/O boundary for the Alpine guest

## Decision

This lane's job is to make the bind-progression boundary
legible -- the Alpine guest must walk toward virtio-blk driver
bind + block-layer I/O as far as it honestly can, and every step
the walk reaches (or does not reach) must land verbatim in the
census rather than being inferred from silence. The
instrumentation lives entirely in `vmm_smoke` (test-domain):
a bind-progression ledger on the virtio-pci transport's device
status byte, a guest-line token census for virtio-blk evidence,
and the committed canonical carrier log as the run record.
Zero `kernel/src` + `shared/` bytes; no guest-visible hardware
behavior changes.

### The instrument: `W15BlkBind` bind-progression ledger

Prior runs could say "the blk datapath saw zero traffic" (the
`w14 done:` chain census) but not *where* the guest stopped on
the virtio negotiation path -- enumerated-but-never-probed reads
identically to probed-and-stalled in a chains-only ledger. The
`W15BlkBind` census closes that gap on the device status byte
the virtio spec defines:

- `st` -- the final status value.
- `bits` -- the OR accumulator over every observed status byte.
  `bits == 0` means the status register was never written (no
  ACK, no DRIVER): the verdict "never probed". `bits == 0x3`
  (ACK|DRIVER, no FEATURES_OK) means the transport probed and
  stalled at negotiation. `bits == 0xF` means the transport
  bound and the park is function-driver side.
- `trans`/`resets` -- status transitions and observed
  transitions into 0; a write of `0` while the byte is
  already 0 -- including a first-write reset -- produces no
  transition and is invisible to the census (the
  write-0-at-0 case is indistinguishable from untouched;
  `bits` covers every nonzero state).
- `fok`/`facc`/`offered` -- the FEATURES_OK latch, the
  guest-accepted feature bitmap, and the host-offered bitmap
  (an offer made and never accepted is a real datapoint).
- `vlines` -- guest serial lines carrying virtio-blk evidence
  tokens in the bounded forms the lane's own absence proof
  pins (`virtio_blk`, `virtio-pci`, `vda:`, `vda1`,
  `/dev/vda`), so the guest's own probe prints count where
  silence would otherwise be ambiguous.

The poll samples on the same cadence as the sibling MSI-X
census (per serviced exit + park service quantum), so status
writes made while the vCPU waits still commit to the ledger --
the device model applies io-surface writes before the exit
class lands.

### Print site discipline

The `w15 blk:` line prints once per census block at the same
two sites the sibling ledgers use (the halt-arm census and the
run-end census), gated on the blk device's presence. It is a
separate line -- not appended to `w14 blk done:` -- because
sibling pins assert that ledger's field shape verbatim.

### Zero model-door edits

No change was needed in `vmm_smoke/src/virtio/*` or the boot
staging surface, and none was made beyond the census: the
transport already records the status byte the guest would
write, the feature offer/accept bitmaps, and queue-engine
state. Reading them is instrumentation, not behavior.

## The [DECISAO]-grade fork the run names

The measured boundary is *deeper* than "transport probed,
function driver absent" (see the lane doc for the verbatim
numbers). Unblocking mount needs decisions a lane cannot make
unilaterally:

1. **ACPI root bridge (model door)** -- the vmm-authored DSDT
   is a 7-byte empty `Scope(\_SB_) {}` stub: no PNP0A03/PNP0A08
   root-bridge object exists for the guest's ACPI PCI init to
   attach. The committed run shows only shallow conf1-class
   reads (five on the blk function, `absent=31` empty slots)
   and zero config writes the whole boot -- no root-bus claim
   print, no BAR sizing, no COMMAND enable. Growing the DSDT
   with a real `\_SB_.PCI0` device (`_HID`, `_CRS`, `_ADR`) is
   a vmm_smoke-authorable, guest-visible-hardware-description
   door -- a lane-worthy change, not a side-quest inside this
   one.
2. **virtio_blk availability (payload decision)** -- the
   committed Alpine 6.6.14-0-virt image carries the virtio core
   + `virtio-pci` transport (modern + legacy) but no
   `virtio_blk` (zero hits in the extracted vmlinux; the
   initramfs ships zero kernel modules and a static
   no-loader `/init`; the panic's `Modules linked in:` list is
   empty). Even a fully-enumerated, transport-bound device has
   no function driver to claim it. Options: rebuild the payload
   config `CONFIG_VIRTIO_BLK=y`, ship `virtio_blk.ko` + an
   insmod-capable init in the cpio, or re-aim the carrier at
   the LDD buildroot payload (`CONFIG_VIRTIO_BLK=y`, already
   proven end-to-end in w14-virtio-blk-e2e) -- each is a
   payload-level fork with its own provenance, not a silence
   fix.
3. **A filesystem to mount** -- `W11Disk` is a 16,384-sector
   scratch image (MBR signature + tag, no filesystem), and the
   committed cmdline names no `root=`; `mount()` of a rootfs
   requires an image-class payload decision in addition to the
   driver.
4. **The sibling entry-path frontier** -- the run still parks
   at the post-userspace bound (`error_entry` on a user VA on
   the first demand fault; init's PID-1 dies before any
   mount()-issuing code runs). Even a bound block driver
   reaches no mount syscall until that frontier moves.

The datapath itself is already proven end-to-end on this same
model by the w14-virtio-blk-e2e lane (the LDD guest bound
`virtio_blk`, programmed the requestq, and submitted real
sector I/O the model served) -- this lane's run reports where
the *Alpine* payload's own walk stops, which is the
boundary-discovery ask.
