# r31-k — the parked K legs (Phase 31): exact invocations for the AMD nested-KVM box

**Class: K-pending (AMD box provisioning — user-owned).** Nothing in
this file is evidence. It is the run-ready record the plan requires:
when the box exists, these legs execute as the phase's `r31-k`
evidence step without re-planning (P31-R6). Serial logs + `.cmd.txt`
sidecars land in `kernel/logs/r31-k/` (force-add — `*.log` is
gitignored). Final form at lane **31.9**: `kernel/logs/r30-k/NOTES.md`
legs **K-1..K-5** (+ the A-29-1 full traversal
`Cpuid→Io→Msr→Msr→Npf→Halt`, the §9.5 currency pin, and the F-22-9
wrapper table) are carried verbatim below — deltas noted per leg —
and the Phase-31 guest legs **31-K1..31-K6** are recorded run-ready
(the lanes' naming kept: console 31-K1 by 31.3, vsock 31-K2/K3/K4 by
31.4, the enumeration + notify-histogram rows appended by 31.9).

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

## The carried r30-k legs (verbatim carries — deltas noted per leg)

The carried legs' invocations reference the r30-k launch block; it is
carried verbatim here so the record stays self-contained. The r30-k
log destinations stay as written (`kernel/logs/r30-k/`) — under the
phase-31 evidence step a copy also lands in `kernel/logs/r31-k/`;
record whichever the box produces.

<details><summary><b>r30-k runner block (verbatim carry)</b></summary>

```bash
set -euo pipefail
cd <repo>                       # this tree, lane branch or its merge

cargo build -p veridian-bootloader --target x86_64-unknown-uefi --release
cargo build -p veridian-kernel --target x86_64-unknown-none --release \
    --features r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm

RUSTFLAGS_INIT='-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker'
RUSTFLAGS="$RUSTFLAGS_INIT" cargo build -p init --target x86_64-unknown-none --release

RUSTFLAGS_AGENT='-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker'
RUSTFLAGS="$RUSTFLAGS_AGENT" cargo build -p vmm_smoke --target x86_64-unknown-none --release

# Stage the ESP + initramfs (r30-6 layout):
esp=target/esp-k
mkdir -p "$esp/EFI/BOOT" "$esp/EFI/veridian" target/r30-k-stage
objcopy="$(find "$(rustc --print sysroot)/lib/rustlib" -type f -name 'llvm-objcopy*' | head -n 1)"
"$objcopy" -O binary \
    target/x86_64-unknown-none/release/veridian-kernel \
    target/x86_64-unknown-none/release/veridian-kernel.bin
cp target/x86_64-unknown-uefi/release/veridian-bootloader.efi "$esp/EFI/BOOT/BOOTX64.EFI"
cp target/x86_64-unknown-none/release/veridian-kernel.bin    "$esp/EFI/veridian/kernel.bin"
cp target/x86_64-unknown-none/release/init                   "$esp/EFI/veridian/init.elf"
cp target/x86_64-unknown-none/release/vmm_smoke              target/r30-k-stage/vmm_smoke.elf
(cd target/r30-k-stage && tar --format=ustar -cf ../esp-k/EFI/veridian/initramfs.tar vmm_smoke.elf)

mkdir -p kernel/logs/r30-k
cp /usr/share/OVMF/OVMF_VARS_4M.fd kernel/logs/r30-k/OVMF_VARS.fd   # 4M pair preferred
qemu-system-x86_64 \
    -accel kvm -cpu host,+nx,+xsave,+svm,+npt,+nrip-save \
    -machine q35 -m 256 -smp 4 \
    -serial stdio -no-reboot -no-shutdown -display none \
    -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
    -drive if=pflash,format=raw,file=kernel/logs/r30-k/OVMF_VARS.fd \
    -drive format=raw,file=fat:rw:target/esp-k \
    2>&1 | tee kernel/logs/r30-k/r30-k-kvm.log
```

</details>

### K-1 — the refusal leg re-run under KVM (gate must NOT fire) — carried verbatim

**K-pending (AMD box provisioning — user-owned).** On an NRIPS-capable
guest CPU the P29-R5 precondition must pass: `SYS_VCPU_RUN` returns
`Ok`, not `SYS_ERR_VM_UNSUPPORTED`. Expected serial delta vs the TCG
leg (`kernel/logs/r30-6/`): the marker pair `[VM] SYS_VCPU_RUN: nrips`
/ `[VMM] VCPU_RUN refused: nrips` is **absent**, replaced by real
`[vmm_smoke] vcpu_run[i] exit=...` records. This leg proves the gate
refuses on missing NRIPS only — no over-refusal. Invocation: the
runner block above; evidence line = the first `vcpu_run[0] exit=` row
lands (any kind), following `intercepts armed`. **30.6 delta:** on the
merged tree the door chain (7b) and the sweep legs (7c/8/8b) now sit
between the refusal site and exit — under KVM they run AFTER the live
run loop instead: `vcpu_regs` writes survive first entry (30.1's
host pin), inject lands on a vcpu that has run, pause latches on a
previously-entered vcpu, and the teardown masks read non-zero
(`ever_entered=true`, `run_cpu_mask != 0x0`) — record whichever set
the box produces; the TCG-valued assertions are the refusal-leg
substitute, not K claims.

**31.9 delta:** none — carried verbatim. (31.8's
`MAX_IO_INTERCEPTS` 16→64 only widens headroom; K-1 arms the same
small intercept set.)

### K-2 — real `vmrun` exit matrix (the closed table exercised live) — carried verbatim

**K-pending (AMD box provisioning — user-owned).**
`svm_exitcode_to_vmexit` (`kernel/src/vm.rs`) is total and closed —
the r29_4 host enumeration test covers it abstractly; the K run
exercises it live. The checked-in 4 KiB blob
(`vmm_smoke/payload/blob.bin`, listing `blob.asm`) executes
`CPUID → OUT 0xE9 → RDMSR 0xC0010114 → WRMSR → mov ax,[0x2000] → HLT`,
one #VMEXIT per instruction under the armed intercepts.

**30.6 update — the A-29-1 full-traversal variant is now answerable.**
Row 71 (`SYS_VCPU_REGS`) is allocated and TCG-evidenced (30.1): the
door can write CPUID/IN/RDMSR results back and advance guest RIP
(`SET_RIP`/write ops) between exits, so the leg's expectation upgrades
from the repeated-`exit=CPUID` outcome to the full traversal
`Cpuid→Io→Msr→Msr→Npf→Halt` — each exit a real hardware
`VMRUN`→`#VMEXIT` through `svm_vmrun_stub` → `svm_exitcode_to_vmexit`
→ the RDX/R8/R9 wire, closing on `[vmm_smoke] guest exit matrix
observed (K-class)`. A repeated-CPUID stream on the box would now be a
finding (the door exists to progress the program), not the expected
outcome — record whichever the box produces and promote neither way
(P29-R8). The 30.1 vmm_smoke leg already programs RAX/RIP through the
door on the parked vcpu; the traversal variant drives the same door
between exits.

**F-29-06 gate (pinned at 30.6):** `guest exit matrix observed`
requires **at least one NAMED exit kind** — `vmm_smoke` only prints
the matrix marker when `named_exit` (`exit != VCPU_RUN_EXIT_UNKNOWN`)
is true; an all-UNKNOWN stream prints `guest exits all-UNKNOWN —
consistency check?` and does not satisfy the gate (tightened by 29.7d;
verified in `vmm_smoke/src/main.rs` — no further change needed this
phase).

**31.9 delta:** none — carried verbatim.

### K-3 — host-tick `ExternalInterrupt` preemption pin (DQ-29-8) — carried verbatim

**K-pending (AMD box provisioning — user-owned).** `svm_vcpu_run` arms
`set_intr_intercepts` (MISC2 INTR|NMI) and runs the entry under masked
host interrupts; a host scheduler tick landing inside the guest window
must surface as `VmExit::ExternalInterrupt{vector}` with the physical
LAPIC vector — `Timer` stays reserved for a guest-visible timer
intercept (Phase 36). **Pin:** any host-interrupt exit in the log must
decode to `EXTERNAL_INTERRUPT` carrying the LAPIC vector (kernel-side
`[SVM] #VMEXIT` record with EXIT_INTR `0x60`/EXIT_NMI `0x61`, or
EXIT_VINTR `0x64` reporting the *delivered virtual* vector);
`exit=TIMER` anywhere is a failure. Zero observations is a timing
non-observation, not a failure — re-run or raise `-smp`. Invocation:
the runner block above (same boot as K-1/K-2).

**31.9 delta:** none — carried verbatim.

### K-4 — live pause/teardown on a Vm that actually ran — carried verbatim

**K-pending (AMD box provisioning — user-owned).** After the exit
records, `SYS_VCPU_PAUSE` on the run-latched vcpu (pause lands at the
next interceptable point — HLT intercept armed at set time, §9.4),
then the unmaps and `SYS_PROCESS_EXIT` run the §9 teardown pass
against a Vm/Vcpu that executed real `vmrun`s: quarantine → dissolve
ordering, CSpace destruction, ASID release — with no kernel fault or
panic inside the evidence window. Pinned tail markers:
`[vmm_smoke] vcpu paused` → `[vmm_smoke] exiting; teardown via
SYS_PROCESS_EXIT`. Invocation: the runner block above (same boot).

**30.6 delta:** the never-entered variant is now T-evidenced —
`kernel/logs/r30-6/r30-6-tcg.log` carries `[TEARDOWN] vCPU 1 freed
ever_entered=false` → `Vm 1 freed run_cpu_mask=0x0` → `GuestMemory 1
flush_cpu_mask=0x0` → the host-gated SVM quarantine → `[A3] process
exit` in rank order, and the runner fails on a non-zero mask
(§9.5: refused RUN + refused lifecycle ops write NO records —
extends the P29-R5 pin). The K leg is the live counterpart: same
markers on a Vm whose `ever_entered=true` and masks are non-zero —
the flush mask then carries the real run-CPU set into the (still
host-gated) gmem teardown.

**31.9 delta:** carried verbatim; the §9 teardown internals changed
under it (31.8 — N6/F-30-06-1): `destroy_cspace` Phase-2 sweeps into
the shared `DESTROY_CANDIDATES` static (`MAX_DESTROY_CANDIDATES=16384`,
so the 256-candidate preflight overflow the 30.6 record flagged is
discharged; the revoke-before-exit workaround stays as
belt-and-suspenders), and `unmap_4k`'s refuse-on-full is
contract-explicit transient with the orphan-sweep drain named. The
serial teardown text itself is unchanged (31.8 re-ran the r30-6 sweep
byte-identical modulo one serial-interleave artifact) — the markers
above stand.

### K-5 — bulk-map live-map sanity (new at 30.6)

**K-pending (AMD box provisioning — user-owned).** The A-30-2
`SYS_GMEM_MAP_RANGE` window is TCG-evidenced as door mechanics
(window cnode → intervals → overlap refusal → shrink/split); the live
leg checks the bulk-mapped range under real `vmrun`: a bulk-mapped GPA
serves reads/writes/executions identically to a single-mapped page (no
NPF on a covered GPA; an NPF on an uncovered interior GPA after the
head/tail/interior unmaps is the expected hole). Invocation: the
runner block above (same boot) — the 30.2 window stays mapped through
the run loop under KVM since `vcpu_run` precedes the revoke leg; record
the first access through a bulk-mapped GPA and the hole behaviour.

**31.9 delta:** carried verbatim; 31.8's `map_range` coalescing means
adjacent contiguous same-perms commits merge into the live interval —
the window may consume fewer tracker slots than the r30-6-era
accounting, with no change to the leg's expectation.

### §9.5 currency cleanliness (30.6 extension of the P29-R5 pin) — carried verbatim

**T-evidenced at 30.6; K leg records the live counterpart.** Refused
RUN (`MissingCapability("nrips")`) + refused lifecycle ops
(`vm_inject_interrupt`/`vcpu_pause` on wrong-typed caps) write NO
currency records: `run_cpu_mask`/`flush_cpu_mask` read `0x0` at
teardown and `ever_entered=false` — the `result.is_ok()`-gated
`record_run_cpu` is the only writer (host pin: r30_6). On the K box
the masks are expected non-zero (real runs) — the pin is that they
carry exactly the CPUs the vcpu ran on.

**31.9 delta:** none — carried verbatim.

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

### 31-K2 — AF_VSOCK stream connect CID 3 → 2:1024 (lane 31.4)

**K-pending (AMD box provisioning — user-owned).** The 31.4
`vmm_smoke/src/virtio/vsock.rs` model is H-evidenced end to end on
host (`r31_4` — identity, connect/refuse, credit accounting, teardown
races, the malformed-input battery). The live leg boots the same
Linux payload with the virtio-vsock device presented on the modeled
PCI slot (id `0x1053`, class `0x00_ff_00`, BAR layout exactly the
31.1 transport's). The guest's `virtio_vsock` module auto-assigns
CID 3 (the devcfg `guest_cid` leg pinned in r31_4) and userspace
opens `AF_VSOCK`/`SOCK_STREAM` to `(2, 1024)` — host CID
`VB_VSOCK_HOST_CID`, the VB1 bind port `VB_VSOCK_PORT` — where the
vmm endpoint accepts.

**Expected evidence** (serial log `kernel/logs/r31-k/r31-k-vsock.log`):

- the `virtio_vsock`/`virtio-pci` bind records for `0x1053` (the same
  enumeration leg as 31-K1's device — both can ride one boot);
- `connect(2, 1024)` returns success — the emitted packet is
  `op=RESPONSE` with `src_cid=2, src_port=1024` (never `RST` on the
  accept path — the host pin `connect_accept_path` is the table);
- a guest `write()` lands as an `RW` packet inside the advertised
  `buf_alloc` window — no `CreditExceeded`, no `NEEDS_RESET` latch;
- the conn's credit accounting on the wire matches the host pins:
  every emitted packet carries `buf_alloc = VSOCK_RX_CAP`, `fwd_cnt`
  advances exactly with consumed inbound bytes;
- `Npf` dispatch stays page-local on the notify doorbells (the
  P31-R2 check, same as 31-K1).

**Invocation (run-ready):** the 31-K1 launch block verbatim, with the
guest initramfs's tool set including the vsock probe
(`target/linux-guest/initramfs.cpio` carries it per the DQ-31-8
recipe) — e.g. `vsock-test --peer-cid 2 --peer-port 1024
--expect-connect` then a fixed-pattern write. The vmm-side serial
lines are authored with the runner; the pinned outcome is state-level
(RESPONSE on the wire, conn live, credit counters exact).

**Verdict rule:** PASS = connect succeeds with `RESPONSE`, the data
leg lands within the window, and teardown packets behave per the
host pins (duplicate `RST` absorbed; post-close packets answered
`RST`). Any `NEEDS_RESET` latch, `RST` on a fresh connect, or a
credit-violation acceptance is a finding — record verbatim, promote
nothing (P31-R6).

### 31-K3 — VB1 HELLO → OPEN → PING/PONG over the vsock conn (lanes 31.4 + 31.5)

**K-pending.** The `vbridge` guest agent (the DQ-31-8-carried
`tools/linux-guest` recipe's connector — the 31.5 connector-double's
real counterpart) dials `(2, 1024)` as in 31-K2 and speaks the frozen
`shared/src/vbridge_contract.rs` wire over the established
`VsockConn`: `HELLO` → `HELLO_ACK` carrying the epoch (§3), then
`PING(nonce)` → `PONG(nonce)` echo. This is the in-process
`VsockEndpoint` binding the lanes defined — the VB1 accepter session
machine mounted behind the vsock conn — exercised over a real
stream.

**Expected evidence** (same log, later lines):

- the session reaches `OPEN` (HELLO_ACK carries the epoch base+1 —
  the `r31_5` epoch rule on the wire);
- the PONG nonce echoes the PING's verbatim
  (`pong_nonce_mismatch_is_malformed` is the host pin);
- a deliberately malformed guest frame draws the contract's typed
  ERR then close — the r31_5 legality matrix as the expectation
  table.

**Verdict rule:** PASS = OPEN reached + PONG echoes + malformed
input is answered ERR-then-close. Anything else is a finding —
record verbatim.

### 31-K4 — transport reset recovery (lane 31.4)

**K-pending.** A driver-issued reset (status-0 write — e.g. module
reload or a fault-inject reset on the guest side) drops every conn
and arms `VIRTIO_VSOCK_EVENT_TRANSPORT_RESET` (id 0): the next posted
event buffer is filled `{id = 0}` (4 bytes), and a fresh connect
re-opens. The host pin `event_queue_semantics` is the expectation
table.

**Verdict rule:** PASS = the reset event lands exactly once,
`{id=0}`, and the post-reset re-negotiation + re-connect completes.
`NEEDS_RESET` latching on a clean reset, or a stale conn surviving
it, is a finding.

### 31-K5 — virtio-pci enumeration at CF8/CFC (lane 31.9 — the P31-R2 intercept program)

**K-pending (AMD box provisioning — user-owned).** The guest's PCI
enumeration drives config mechanism #1 at ports `0xCF8`/`0xCFC`, and
per P31-R2 every virtio configuration structure lives in an I/O BAR —
so the whole enumeration + config surface arrives as fully-decoded
`Io` exits (port|size|write in R8, value in R9), never as instruction
decodes. The intercept program the vmm arms via
`SYS_VM_SET_IO_INTERCEPT` (row 58) is:

```text
0xCF8 (4 B) + 0xCFC (4 B)                          — config addr/data
per virtio device, armed when the guest writes BAR0's base:
    common-cfg window  (56 B → ≤14 ×4B entries)
    ISR data port      (≤2 ×1/2B entries)
    device-cfg fields  (console 8 B / vsock 8 B → ≤2 entries each)
```

Two devices ⇒ ≲ 40 entries — inside the DQ-31-1(a) disposition
(`MAX_IO_INTERCEPTS=64`; a 65th call is still refused fail-closed).
Any undecoded config access or a missing intercept in that list means
the guest either stalls or silently reads wrong values — both show on
the serial record.

**Expected evidence** (same boots as 31-K1/31-K2, the early lines):

- `Io` exits at `0xCF8`/`0xCFC` carrying the guest's bus/device
  selects, then per-device BAR0 windows armed at BAR-write time;
- `virtio-pci`/`virtio_console`/`virtio_vsock` probe + bind records
  for `0x1043` and `0x1053` — enumeration completed through decoded
  exits alone;
- device-cfg reads returning the modeled values (`cols`/`rows` /
  `guest_cid=3`) with `size`/`write` fields byte-exact on the wire;
- zero `Npf` exits during the enumeration window (the notify BAR is
  never mapped; the MSI-X table lives in the RAM-backed BAR — writes
  land silently, observed lazily per P31-R3/DQ-31-5).

**Invocation (run-ready):** the 31-K1 launch block verbatim — the
enumeration window precedes every device leg in the same boot; the
serial record is `kernel/logs/r31-k/r31-k-enum.log` (a copy of the
boot log, or the boot log itself annotated).

**Verdict rule:** PASS = both devices bind with every config access
arriving as a decoded `Io` exit inside the armed program, and the
intercept count stays ≤ 64. An `Io` exit on an unarmed virtio window,
a guest-visible wrong value, or a 65th intercept demand is a finding
— record verbatim, promote nothing (P31-R6).

### 31-K6 — `Npf`-only-on-notify-pages histogram gate (lane 31.9 — the P31-R2 check)

**K-pending (AMD box provisioning — user-owned).** P31-R2 makes the
notify doorbell the *only* guest MMIO the vmm accepts: notify pages
are never `GMEM_MAP`ped, so a doorbell write is an `Npf` exit whose
GPA identifies the queue (`notify_off_multiplier` = one page per
queue). Everything else — descriptor/avail/used rings, the MSI-X
table/PBA — lives in guest RAM the vmm mapped itself, so a `Npf` on
any of it cannot occur by construction; any other `Npf` stays fatal.
This leg is the honesty gate on that claim: the K log must carry an
exit-kind histogram proving every `Npf` GPA lands inside a queue's
notify page (BAR1's window), and nothing else intercepts MMIO.

**Expected evidence** (histogram over the same boots' serial logs —
`r31-k-enum.log`/`r31-k-console.log`/`r31-k-vsock.log`):

- every `Npf` record's GPA satisfies `notify_base ≤ gpa <
  notify_base + queues·0x1000`, i.e. it decodes to a live queue's
  doorbell;
- zero `Npf` exits on data-page GPAs (descriptor/avail/used rings,
  MSI-X table/PBA, devcfg — none of those can intercept);
- the histogram closes on the boot's totals (Σ `Npf` = doorbell
  count recorded by the legs above).

**Invocation (run-ready):** post-pass over each serial log, e.g.

```bash
grep -o 'exit=Npf[^]]*' kernel/logs/r31-k/r31-k-console.log \
    | grep -o 'gpa=0x[0-9a-f]*' | sort | uniq -c
# every bucket must fall inside BAR1's notify window
```

**Verdict rule:** PASS = the `Npf` histogram is empty outside the
notify pages. A single `Npf` anywhere else — or an `Npf` whose GPA
decodes to no configured queue — is a P31-R2 violation: record
verbatim, promote nothing.

## F-22-9 — `libveridian` wrapper coverage (carried from r30-k, current at 31.9)

The Vm-family ABI block is R0_E1 rows 50–59 plus the 30.1/30.2
allocations at rows 71/73. `vmm_smoke/src/main.rs` exercises EVERY
allocated row — unchanged this phase (A-31-0 verified: no new ABI
row was allocated, and the DQ-31-1 `MAX_IO_INTERCEPTS` bump is an
internal bound, not a row):

| ABI row | Syscall | `libveridian` wrapper | Used by vmm_smoke |
|---|---|---|---|
| 50 | `SYS_VM_CREATE` | `vm_create` | yes |
| 51 | `SYS_VCPU_CREATE` | `vcpu_create` | yes |
| 52 | `SYS_VCPU_RUN` | `vcpu_run` | yes |
| 53 | `SYS_VCPU_PAUSE` | `vcpu_pause` | yes (never-entered leg) |
| 54 | `SYS_GMEM_MAP` | `gmem_map` | yes |
| 55 | `SYS_GMEM_UNMAP` | `gmem_unmap` | yes (ordered + re-unmap refusal) |
| 56 | `SYS_VM_INJECT_INTERRUPT` | `vm_inject_interrupt` | **yes — landed at 30.6** |
| 57 | `SYS_VM_SET_MSR_INTERCEPT` | `vm_set_msr_intercept` | yes |
| 58 | `SYS_VM_SET_IO_INTERCEPT` | `vm_set_io_intercept` | yes |
| 59 | `SYS_VM_DERIVE_GMEM` | `vm_derive_gmem` | yes |
| 71 | `SYS_VCPU_REGS` | `vcpu_regs`/`vcpu_reg_read`/`vcpu_reg_write`/`vcpu_set_rip`/`vcpu_read_nrip` | yes (30.1) |
| 73 | `SYS_GMEM_MAP_RANGE` | `gmem_map_range` | yes (30.2) |

**Missing wrappers: none.**

## Carries re-affirmed at 31.9 (sweep record — see PLAN-PHASE31.md)

- DQ-28-7/DQ-29-7: the e1000/raw-MMIO rulings stay **OPEN**, decided
  at the passthrough phase's planning (roadmap Phase 32) — verbatim
  re-affirmation, no pre-decision this phase.
- F-13 (IRQ-driven fault drain) and F-15 (IRQ bind/ack leg
  unexecuted): carried open, unchanged.
- 28.6 deferrals — (a) `push_send`/`push_recv` TOCTOU and (b)
  ai_daemon `-smp 1` panic artifact: carried, not scheduled. (31.7
  observed the (b) tail again on its TCG runs — the documented
  artifact stands.)
- I.3B multi-AP KVM HOLD: unchanged — the same missing K substrate
  as the legs above.
- F-30-06-1 → **discharged at 31.8** (candidate-table sizing —
  `MAX_DESTROY_CANDIDATES=16384`; the 30.6 observation's workaround
  stays belt-and-suspenders).
- N6 → **discharged at 31.8** (`map_range` coalescing + the
  contract-explicit transient refuse + named drain set).
- F-30-05-1 → **discharged at 31.7** (used-cursor reconcile + chain
  restore on every exit; `device-err-recovery` re-pinned FAIL→PASS,
  FAIL record preserved in log history).
- F-30-05-2 + F-30-05-4 → **discharged at 31.6/31.7** (A-31-BLK
  ratified and landed: `D3_OP_CLOSE` + normative pull-cursor lifetime;
  BLK-CONF v3 rows 22..28 green on TCG).
- F-30-05-3 → **left open — recorded residual** (LBA5 unpinnable by
  construction: the provider svc rewrites it).
- F-30-05-5 → **discharged at 31.7** (`image_byte` period 256→64 KiB
  in the loopback extension).
- N9 → architect-owned (AD-3 amendment queue — the Buildroot→Alpine
  correction is already recorded in RING0_ROADMAP/phase-11_5);
  recorded only, no lane edit.
- N10 → recorded, no code change (cosmetic serial interleave; the
  31.8 re-run showed the same class once more).
- Forced-exit doorbell (`SYS_VCPU_KICK`), MSI/MSI-X-authored IRQs,
  trigger/polarity, async VMM channel → **Phase 36** (R0_8 §7.1/§11);
  RX-injection latency stays bounded by the host tick — the honesty
  row stands recorded here.
- 31.2 observed-behaviour pins → carried verbatim to 31-rev's
  attention list (see the plan's carries table).
