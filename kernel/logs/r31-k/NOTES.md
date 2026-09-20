# r31-k — the parked K legs (Phase 31): exact invocations for the AMD nested-KVM box

**Class: K-pending (AMD box provisioning — user-owned).** Nothing in
this file is evidence. It is the run-ready record the plan requires:
when the box exists, these legs execute as the phase's `r31-k`
evidence step without re-planning (P31-R6). Serial logs + `.cmd.txt`
sidecars land in `kernel/logs/r31-k/` (force-add — `*.log` is
gitignored). This file is created by lane **31.3** carrying its
console guest leg; the vsock + VB1 legs and the `Npf`-only histogram
gate are appended by their own lanes, and lane **31.9** carries
`kernel/logs/r30-k/NOTES.md` K-1..K-5 (+ the A-29-1 full traversal)
in verbatim — until then this file is exactly the 31.3 leg.

## Why these legs are K-only (the DQ-29-1 bound) — carried verbatim

QEMU TCG on this box (6.2.0; consistent with the roadmap lane's probes
on 6.2 and 9.2) advertises `svm`+`npt` to guests but **not**
`nrip-save` on the pinned profile CPU (`qemu64,+svm,+npt`; also `max`)
— `kernel/logs/r29-dq/` has the verbatim QMP transcript. The kernel's
standing ruling refuses SVM guests without NRIPS
(`svm.rs` → `MissingCapability("nrips")`, no byte-advance/shadow-paging
fallback — P29-R5). Every Devin box is Intel (`vmx` host flag,
`/dev/kvm` Intel-only; no `svm` in `/proc/cpuinfo`), so TCG *cannot*
fill `next_rip` and KVM-on-Intel has no SVM at all — **the runtime legs
cannot run on Devin boxes.** K requires an AMD host with:

```text
test -e /dev/kvm
grep -m1 '^flags' /proc/cpuinfo | grep -qw svm
grep -m1 '^flags' /proc/cpuinfo | grep -qw npt
grep -m1 '^flags' /proc/cpuinfo | grep -qw nrip_save
cat /sys/module/kvm_amd/parameters/nested   # must print 1 (or Y)
```

(VeridianOS runs as the outer guest; nested SVM is what exposes the
SVM/NPT/NRIPS the run arm probes.)

## The runner shape

The Phase-31 legs ride the `linux-guest-smoke` profile of
`tools/run-qemu-linux-kvm.sh` — the existing Linux-payload boot
(`hypervisor-linux-smoke linux-guest-embedded-payload` kernel
features, the np/nrips HypervisorProbe gate baked into the runner's
[GATE] block) — with the phase-31 device deltas below. The r30-k
runner block (`tools/run-r30-6-tcg.sh` → KVM swap) stays the
vmm_smoke-door carrier; a step's leg names which runner it rides.
Both are the same outer-guest posture:

```text
accel:  -accel kvm
cpu:    -cpu host,+nx,+xsave,+svm,+npt,+nrip-save
machine: -machine q35 -m 256 -smp 4 -serial stdio -no-reboot -no-shutdown
firmware: OVMF_CODE_4M.fd (readonly pflash) + a per-run OVMF_VARS copy
```

## The parked Phase-31 legs

### 31-K1 — hvc0 console path: `console=hvc0` cmdline, `/init` arrival via hvc0 (lane 31.3)

**K-pending (AMD box provisioning — user-owned).** The 31.3
`vmm_smoke/src/virtio/console.rs` model is H-evidenced end to end on
host (cfg bounds, RX/TX packet shapes, feature set, reset, hostile
matrix — `r31_3`). The live leg boots the Linux payload through
`vmm_smoke` with the virtio-console device presented on the modeled
PCI slot (id `0x1043`, class `0x07_80_00`, BAR layout exactly the
31.1 transport's) and the model's `ConsoleSink` bound to the host-log
door that emits `[VMM][hvc0]`-prefixed lines. The guest's Linux
cmdline carries `console=hvc0` (the `LINUX_CMDLINE` const's
`console=ttyS0,115200` field swapped for the hvc0 device — the
payload validator's shape gates stay: NUL-terminated, ≤1 page,
UTF-8).

**Expected evidence** (serial log `kernel/logs/r31-k/r31-k-console.log`):

- the driver's probe line — the pci/virtio identification of the
  device (e.g. `virtio-pci`/`virtio_console` bind records) —
  following the 31.1-style enumeration the kernel already logs;
- `/init` console output arriving **via hvc0**, mirrored through the
  sink as `[VMM][hvc0]`-prefixed host-log lines — the arrival marker
  is `/init`'s banner line, byte-equal to the guest's own stream;
- an RX leg too where the recipe injects input: host bytes staged via
  `push_rx` land in the guest (e.g. an `init=` shell read echo), each
  leg's `used.len`/IRQ decision matching the host pin's shape;
- `Npf` dispatch stays page-local: every doorbell hits inside the
  queue's notify page (the P31-R2 check — no notification intercept
  outside BAR1's window; the histogram row 31.9 pins).

**Invocation (run-ready):**

```bash
set -euo pipefail
cd <repo>                       # this tree, the phase-31 merge or later

# 1. The outer-guest kernel carrying hypervisor-linux-smoke +
#    linux-guest-embedded-payload, the virtio-console model live in
#    vmm_smoke, and the Linux cmdline's console= field set to hvc0.
cargo build -p veridian-bootloader --target x86_64-unknown-uefi --release
cargo build -p veridian-kernel --target x86_64-unknown-none --release \
    --features r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-linux-smoke,linux-guest-embedded-payload
# init + vmm_smoke use the phase-30 link flags (see r30-k NOTES.md
# "Exact build + launch block" — identical here, verbatim):
RUSTFLAGS_INIT='-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker'
RUSTFLAGS="$RUSTFLAGS_INIT" cargo build -p init --target x86_64-unknown-none --release
RUSTFLAGS_AGENT='-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker'
RUSTFLAGS="$RUSTFLAGS_AGENT" cargo build -p vmm_smoke --target x86_64-unknown-none --release

# 2. The Linux payload (tools/linux-guest recipe — DQ-31-8 carries it
#    to this first K-capable phase; produced at that phase, paths are
#    the runner's defaults):
#      target/linux-guest/bzImage      — guest kernel, cmdline carrying
#                                       console=hvc0
#      target/linux-guest/initramfs.cpio — /init payload

# 3. Stage + launch (the runner's [GATE] block np/nrips-probes first):
mkdir -p kernel/logs/r31-k
tools/run-qemu-linux-kvm.sh --linux-guest-smoke \
    --linux-kernel-path target/linux-guest/bzImage \
    --linux-initramfs-path target/linux-guest/initramfs.cpio \
    2>&1 | tee kernel/logs/r31-k/r31-k-console.log
```

**Verdict rule:** PASS = the device binds, `/init` output arrives via
hvc0 into `[VMM][hvc0]` host-log lines, and every doorbell GPA lands
inside the queue's notify page. Any `NEEDS_RESET` latch, a stuck
ring, or a byte that bypasses the sink is a finding — record verbatim,
promote nothing (P31-R6).

<!-- lanes 31.4+ append their parked legs here; 31.9 carries the
     r30-k legs verbatim into this file. -->
