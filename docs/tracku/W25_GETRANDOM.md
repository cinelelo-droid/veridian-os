# W25-GETRANDOM -- first getrandom(2)/urandom entropy path
# end-to-end in the guest

This lane lands the first **getrandom(2) + /dev/[u]random**
path in the guest: x86_64 syscall nr 318 plus the two char
device read doors, exercised natively by the guest kernel for
its own caller. The w24-virtio-rng lane proved the virtio-rng
DEVICE datapath (requestq chains, byte counts, needs_reset);
no `getrandom(318)` or `/dev/[u]random` read mark existed
anywhere in the tree -- the guest-side syscall leg was
unexercised until this persona.

The lane proves the whole contract honestly:

- `getrandom(buf,16,GRND_INSECURE)` -- the insecure door never
  blocks even on an unseeded pool; real bytes or the verbatim
  rc, never a fabricated fill. It runs FIRST so it cannot
  perturb the seed state the blocking legs then measure.
- `getrandom(buf,16,GRND_NONBLOCK)` -- returns immediately:
  16 real bytes on a seeded pool, a verbatim `-EAGAIN` on an
  unseeded one. Both are honest answers; a fabricated fill
  under NONBLOCK is the only failure.
- `getrandom(buf,16,0)` -- the first BLOCKING call may
  legitimately block until the pool seeds; the wall-clock
  delta is recorded verbatim (`dt=`, guest-ms under the
  ~6000x racing CLOCK_MONOTONIC) rather than asserted either
  way. A `-EAGAIN` under flags=0 is a REAL MODEL DEFECT --
  blocking getrandom must not EAGAIN.
- Two blocking `getrandom` calls return DISTINCT buffers --
  a byte-compare lands `diff=1`; an all-equal or all-zero
  pair is a fabricated read, not entropy.
- Refusal doors, verbatim: `getrandom(buf,0,0)` returns rc 0
  (zero-length is legal); `getrandom((void*)1,16,0)` answers
  `-EFAULT`; `getrandom(buf,16,~0u)` answers `-EINVAL`.
- `read()` on `/dev/urandom` returns real bytes; the FIRST
  `read()` on `/dev/random` follows the same block-or-fill
  honesty rule (dt recorded, never fabricated). The two
  devices' buffers are byte-compared -- distinct reads, not
  copies (`dev diff=1`).
- `getrandom(buf,16,GRND_RANDOM)` -- the random-source flag
  door with its own dt recorded.
- `getrandom(buf,512,0)` -- the >256-byte request: the kernel
  either fills whole or returns its own per-call bound; the
  rc is recorded verbatim, no invented policy.
- The guest byte total (`src gb=`) is the persona-side half
  of the entropy-source cross-check; the census line carries
  the rng leg's device-side ledger verbatim.

## Stage wire (verbatim marks)

```
w25gr ini pid=1 ppid=0 clk=0
w25gr ins rc=16 nz=1 hd=<fp16> ok=1
    # GRND_INSECURE: never blocks even unseeded
w25gr nbk rc=<16|-11> nz=<0|1> hd=<fp16> ok=1
    # GRND_NONBLOCK: honest -EAGAIN when unseeded, never a
    # fabricated fill
w25gr blk rc=16 nz=1 hd=<fp16> dt=<ms> ok=1
    # the first BLOCKING call: dt is the block-until-seeded
    # record; -EAGAIN here is a real model defect
w25gr gnr a=16 b=16 diff=1 nz=1 hd1=<fp16> hd2=<fp16> ok=1
    # two blocking calls return DISTINCT nonzero buffers
w25gr bnd z=0 ef=-14 ei=-22 ok=1
    # len-0 rc 0 / bad-ptr -EFAULT / ~0u flags -EINVAL
w25gr urd rc=16 nz=1 hd=<fp16> ok=1
    # read() on /dev/urandom returns real bytes
w25gr rnd rc=16 nz=1 hd=<fp16> dt=<ms> ok=1
    # first read() on /dev/random: block-or-fill recorded
w25gr dev diff=1 ok=1
    # the two devices' buffers differ byte-wise
w25gr grn rc=16 nz=1 hd=<fp16> dt=<ms> ok=1
    # GRND_RANDOM source door, dt recorded
w25gr big req=512 rc=<rc> ok=1
    # >256-byte request: fills whole or the kernel's own
    # per-call bound, recorded verbatim
w25gr src gb=<sum> ok=1
    # the guest byte total the census-side correlation binds
w25gr all ins=1 nbk=1 blk=1 gnr=1 bnd=1 urd=1 rnd=1 dev=1 grn=1 big=1 src=1 ok=1
```

Every mark emits AFTER its own rc check carrying the rc
verbatim -- zero separate fail marks by construction (a stage
that answers honestly but fails its verdict still posts its
mark with `ok=0`; the census counts the mark, the field names
the outcome). Single process, no emit gate; wire order IS the
causal order `ini < ins < nbk < blk < gnr < bnd < urd < rnd <
dev < grn < big < src < all`.

## Syscall door (x86_64)

`getrandom`=318 and `clock_gettime`=228 in the lane-local
`w25-getrandom-uart.h`; `open`/`read`/`write`/`close`/`ioctl`/
`mount`/`pause`/`getpid`/`getppid`/`exit_group`/`ioperm` ride
the shared `w25-proc-uart.h` (byte-frozen by sibling rev
pins, included only). Flags (uapi linux/random.h):
GRND_NONBLOCK=0x0001, GRND_RANDOM=0x0002, GRND_INSECURE=
0x0004. CLOCK_MONOTONIC=1. Errno (asm-generic errno-base.h):
EFAULT=14, EAGAIN=11, EINVAL=22.

Each fill mark carries `hd=` -- the buffer's head-8-byte
fingerprint, 16 lowercase hex digits, the same shape the
carrier's `w13 rng ... fp=` chain prints device-side. The
host pin asserts **no guest hd ever equals a device fp**: the
kernel remixes device bytes through its own pool before any
getrandom return, so a literal match across the device
boundary could only be a fabricated stream.

## Entropy-source cross-check

The virtio-rng device feeds the guest kernel's entropy pool
through the requestq virtqueue (`CONFIG_HW_RANDOM` +
`CONFIG_HW_RANDOM_VIRTIO` in the guest fragment). The `w25gr
done` census carries the rng leg's device-side ledger
verbatim -- `rqf=` requestq fills, `rqb=` bytes served,
`rqq=` chains served. `rqq>0`/`rqb>0` names that the guest's
bytes COULD have come through the rng virtqueue into the
pool; `src gb=` records the guest-side byte total for the
same correlation. The byte streams themselves can never be
equal across the boundary (kernel remixing), so equality
would be fabrication -- the pin asserts the honest
separation.

Foreign staged feeds (F-W25FP-REV-3 precedent, disclosed):
the union leg paces earlier generations' door-script bytes
onto COM1 RX during the run. Inert for this lane -- the
persona opens `/dev/ttyS0` only for the ECHO-off ioctl and
never reads the console.

## Census

The leg counts all thirteen stage markers in both the
THR-line arm and the tail-flush mirror (`w25gr <stage> `
needles with trailing space) and prints
`w25gr done: ini= ins= nbk= blk= gnr= bnd= urd= rnd= dev= grn= big= src= all= rqf= rqb= rqq=`
at census time, strictly after the w25cl block (source
order).

## stage_span

FEATURED union ELF (`-Tagent.ld`, `--features
w22-virtio-console`), re-measured on the lane-tip tree --
the thirteen `w25gr` census arms plus the `w25gr done` print
unioned on top of the clone3 union; the measure and the band
verdict are recorded verbatim in the loader limit line's
provenance chain (see `init/src/loader.rs`).

Evidence: `kernel/logs/w25-getrandom/carrier-release.host-smp1-m768.log`.
Pins: `kernel/tests/r01a-host/src/r_w25_getrandom.rs`.
Sidecar: `kernel/logs/solo-integration/w25-getrandom.cmd.txt`.
